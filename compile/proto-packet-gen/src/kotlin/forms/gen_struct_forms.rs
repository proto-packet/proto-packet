use crate::jvm::Form;
use crate::kotlin::{
    CodecConstants, FormNames, Getter, KotlinField, KotlinFile, KotlinGenerator, LaidField, Locals,
    Primitive, StoredField, ValueKind,
};
use crate::{Docs, FieldLayout, FieldPresence, GenError, StructLayout};
use code_gen::kotlin::{
    Class, Function, IfStatement, Interface, Object, Property, Var, WithComments, WithCompanion,
    WithFunctions, WithProperties, WithSupertypes,
};
use code_gen::{Block, WithStatements};
use proto_packet_tree::{ModPath, Struct, StructField, TypeDec};

/// Where the bytes of the fields of a struct are, in a form.
#[derive(Copy, Clone)]
enum Bytes<'a> {
    /// At the start of a byte array.
    Array(&'a FormNames),

    /// At the start of a range of a byte array.
    Range(&'a FormNames),
}

impl Bytes<'_> {
    //! Offsets

    /// Gets the name of the bytes.
    fn bytes(&self) -> &str {
        match self {
            Self::Array(names) | Self::Range(names) => names.bytes.as_str(),
        }
    }

    /// Gets the expression of the `offset` from the start of the struct.
    fn at(&self, offset: usize) -> String {
        match self {
            Self::Array(_) => offset.to_string(),
            Self::Range(names) if offset == 0 => names.start.clone(),
            Self::Range(names) => format!("{} + {offset}", names.start),
        }
    }
}

impl KotlinGenerator {
    //! Struct Forms

    /// Generates the code of the `form` of the `structure`.
    pub(crate) fn gen_struct_form(
        &self,
        file: &KotlinFile,
        mod_path: &ModPath,
        type_dec: &TypeDec,
        structure: &Struct,
        form: Form,
    ) -> Result<String, GenError> {
        let layout: StructLayout = StructLayout::new(file.context().layout(), structure);
        let native: String = self.native_name(file, type_dec);
        let constants: CodecConstants = CodecConstants::default();
        let viewers: CodecConstants = CodecConstants::with_suffix("VIEWER");
        let encoders: CodecConstants = CodecConstants::with_suffix("ENCODER");
        let kotlin_fields: Vec<KotlinField<'_>> =
            self.struct_fields(file.context(), mod_path, structure)?;
        let fields: Vec<LaidField<'_>> = kotlin_fields
            .into_iter()
            .zip(structure.fields())
            .enumerate()
            .map(
                |(index, (field, schema_field)): (usize, (KotlinField, &StructField))| {
                    let hint: String = self.field_hint(field.name.as_str());
                    let field_layout: FieldLayout = layout.fields()[index];
                    let is_set: bool =
                        form != Form::Mut || !matches!(field_layout, FieldLayout::Tail { .. });
                    let kind: ValueKind = if is_set {
                        self.form_kind(file, &encoders, hint.as_str(), field.type_tag, form)
                    } else {
                        Self::NO_KIND
                    };
                    LaidField {
                        stored: StoredField {
                            kind,
                            field,
                            docs: Docs::of_member(schema_field),
                        },
                        layout: field_layout,
                        presence: layout.presences()[index],
                    }
                },
            )
            .collect();
        let names: FormNames = FormNames::new(
            self,
            fields.iter().map(|field: &LaidField| field.stored.name()),
        );
        let getters: Vec<Getter> = self.struct_getters(file, &viewers, &names, &fields, form);
        let has_deprecated: bool = self.has_deprecated(&getters);
        let code: String = match form {
            Form::View => {
                let interface: Interface = self.gen_view_interface(file, &native, &getters);
                self.form_code(
                    file,
                    interface,
                    type_dec,
                    &self.view_summary(&native),
                    has_deprecated,
                )
            }
            Form::Ref => {
                let locals: Locals = Locals::new(file);
                let validate: Function =
                    self.gen_struct_validate(file, &locals, &constants, &layout, &fields);
                let (mut class, companion): (Class, Object) = self.gen_range_class(
                    file,
                    type_dec,
                    &names,
                    &getters,
                    &[&constants, &viewers],
                    Some(validate),
                );
                class.set_companion(companion);
                let summary: Vec<String> = vec![format!(
                    " A ref of a [{native}]: a view of its checked bytes, which reads a field when \
                     it is used."
                )];
                self.form_code(file, class, type_dec, &summary, has_deprecated)
            }
            Form::Buf => {
                let (mut class, mut companion): (Class, Object) =
                    self.gen_buf_class(file, type_dec, &names, &getters);
                for field in &fields {
                    if let Some(function) =
                        self.gen_struct_setter(file, field, Bytes::Array(&names))
                    {
                        class.add_function(function);
                    }
                }
                self.add_buf_functions(file, type_dec, &names, &mut class);
                for property in self.gen_codec_constants(&encoders) {
                    companion.add_property(property);
                }
                class.set_companion(companion);
                let summary: Vec<String> = vec![format!(
                    " A buf of a [{native}]: its bytes, which its setters rewrite."
                )];
                self.form_code(file, class, type_dec, &summary, has_deprecated)
            }
            Form::Mut => {
                let (mut class, mut companion): (Class, Object) =
                    self.gen_range_class(file, type_dec, &names, &getters, &[], None);
                for field in &fields {
                    if let Some(function) =
                        self.gen_struct_setter(file, field, Bytes::Range(&names))
                    {
                        class.add_function(function);
                    }
                }
                for property in self.gen_codec_constants(&encoders) {
                    companion.add_property(property);
                }
                class.set_companion(companion);
                let summary: Vec<String> = vec![
                    format!(
                        " A mut of a [{native}]: a view of its checked bytes in a buffer, which sets \
                         its fixed-size fields in place."
                    ),
                    "".to_string(),
                    " A field of a variable size is read-only, since setting it would resize the \
                     buffer."
                        .to_string(),
                ];
                self.form_code(file, class, type_dec, &summary, has_deprecated)
            }
            Form::Builder => {
                let class: Class =
                    self.gen_struct_builder(file, type_dec, &encoders, &layout, &fields);
                let summary: Vec<String> = vec![format!(
                    " A builder of a [{native}], which encodes its fields without creating the \
                     struct."
                )];
                self.form_code(file, class, type_dec, &summary, has_deprecated)
            }
        };
        Ok(code)
    }
}

impl KotlinGenerator {
    //! Struct Getters

    /// Gets the getters of the `fields` of a struct, with what the `form` uses of them.
    fn struct_getters(
        &self,
        file: &KotlinFile,
        viewers: &CodecConstants,
        names: &FormNames,
        fields: &[LaidField],
        form: Form,
    ) -> Vec<Getter> {
        fields
            .iter()
            .map(|field: &LaidField| {
                let stored: &StoredField = &field.stored;
                let nullable: &str = if stored.is_optional() { "?" } else { "" };
                Getter::new(
                    stored.name(),
                    self.field_comments(stored),
                    stored.docs.is_deprecated(),
                )
                .with_types(self, file, form, stored.type_tag(), nullable)
                .with_value(form, || self.struct_value(file, viewers, names, field))
            })
            .collect()
    }

    /// Gets the expression of the value of the `field` in a ref.
    fn struct_value(
        &self,
        file: &KotlinFile,
        viewers: &CodecConstants,
        names: &FormNames,
        field: &LaidField,
    ) -> String {
        let read: String = file.rt("codec.Read");
        let bytes: Bytes = Bytes::Range(names);
        let data: &str = names.bytes.as_str();
        let hint: String = self.field_hint(field.stored.name());
        let value = |start: &str, end: &str| -> String {
            let range: [&str; 3] = [data, start, end];
            self.ref_value(file, viewers, hint.as_str(), field.stored.type_tag(), range)
        };
        let present = |value: String, presence: String| -> String {
            format!("if ({presence}) {value} else null")
        };
        let bit = |offset: usize, bit: u8| -> String {
            format!("{read}.bit({data}, {}, {bit})", bytes.at(offset))
        };
        match field.layout {
            FieldLayout::Bytes { offset, size } => {
                let at: String = bytes.at(offset);
                let value: String = value(at.as_str(), bytes.at(offset + size).as_str());
                match field.presence {
                    FieldPresence::Required => value,
                    FieldPresence::Bit { offset, bit: b } => present(value, bit(offset, b)),
                    FieldPresence::Zero => {
                        present(value, format!("{read}.u16({data}, {at}).toInt() != 0"))
                    }
                    FieldPresence::Empty => unreachable!("a variant is never fixed-size"),
                }
            }
            FieldLayout::Bit { offset, bit: b } => match field.presence {
                FieldPresence::Bit { offset: o, bit: p } => present(bit(offset, b), bit(o, p)),
                _ => bit(offset, b),
            },
            FieldLayout::Tail { ends, count, index } => {
                let start: String = format!("{read}.rangeStart(it)");
                let end: String = format!("{read}.rangeEnd(it)");
                let value: String = value(start.as_str(), end.as_str());
                let entry: String = format!(
                    "{}.entry({data}, {}, {count}, {index}, {})",
                    file.rt("codec.Structs"),
                    bytes.at(ends),
                    names.end
                );
                match field.presence {
                    FieldPresence::Required => format!("{entry}.let {{ {value} }}"),
                    FieldPresence::Bit { offset, bit: b } => {
                        present(format!("{entry}.let {{ {value} }}"), bit(offset, b))
                    }
                    FieldPresence::Empty => format!(
                        "{entry}.let {{ {} }}",
                        present(value, format!("{start} != {end}"))
                    ),
                    FieldPresence::Zero => unreachable!("an enum is never in the tail"),
                }
            }
        }
    }

    /// Gets the doc comment of the `field`.
    pub(crate) fn field_comments(&self, field: &StoredField) -> Vec<String> {
        let mut property: Property = Property::from(Var::from((field.name(), "Unit")));
        let fallback: String = format!("The `{}` field.", field.field.schema_name);
        self.add_comments_or(&mut property, field.docs.comments(), fallback.as_str());
        property.comments().to_vec()
    }
}

impl KotlinGenerator {
    //! Struct Setters

    /// Generates the setter of the `field` of a buf or a mut.
    ///
    /// # Note
    /// - A field in the header is set in place, & a field in the tail rewrites the bytes after it.
    /// - A mut has no setters of the tail.
    /// - An optional field is cleared by `null`.
    fn gen_struct_setter(
        &self,
        file: &KotlinFile,
        field: &LaidField,
        bytes: Bytes,
    ) -> Option<Function> {
        let locals: Locals = Locals::new(file);
        let structs: String = file.rt("codec.Structs");
        let stored: &StoredField = &field.stored;
        let name: &str = stored.name();
        let data: &str = bytes.bytes();
        let writer: String = self.free_name(locals.writer.as_str(), [name, data]);
        let set_bit = |offset: usize, bit: u8, value: &str| -> String {
            format!(
                "{structs}.setBit({data}, {}, {bit}, {value})",
                bytes.at(offset)
            )
        };
        let encode = |block: &mut Block| {
            block.add_statement(self.new_writer(file, writer.as_str()));
            block.add_literal(self.encode_value(&stored.kind, name, writer.as_str()));
        };
        let mut set: Block = Block::default();
        let mut clear: Block = Block::default();
        match field.layout {
            FieldLayout::Bytes { offset, size } => {
                match &stored.kind {
                    ValueKind::Primitive(primitive) => {
                        set.add_literal(self.put_primitive(
                            file,
                            *primitive,
                            data,
                            bytes.at(offset).as_str(),
                            name,
                        ));
                    }
                    _ => {
                        encode(&mut set);
                        set.add_literal(format!(
                            "{structs}.put({data}, {}, {writer})",
                            bytes.at(offset)
                        ));
                    }
                }
                match field.presence {
                    FieldPresence::Bit { offset: o, bit: b } => {
                        set.add_literal(set_bit(o, b, "true"));
                        clear.add_literal(format!(
                            "{structs}.clear({data}, {}, {size})",
                            bytes.at(offset)
                        ));
                        clear.add_literal(set_bit(o, b, "false"));
                    }
                    FieldPresence::Zero => {
                        clear.add_literal(format!(
                            "{structs}.putShort({data}, {}, 0)",
                            bytes.at(offset)
                        ));
                    }
                    FieldPresence::Required | FieldPresence::Empty => {}
                }
            }
            FieldLayout::Bit { offset, bit } => {
                set.add_literal(set_bit(offset, bit, name));
                if let FieldPresence::Bit { offset: o, bit: b } = field.presence {
                    set.add_literal(set_bit(o, b, "true"));
                    clear.add_literal(set_bit(offset, bit, "false"));
                    clear.add_literal(set_bit(o, b, "false"));
                }
            }
            FieldLayout::Tail { ends, count, index } => {
                let Bytes::Array(_) = bytes else {
                    return None;
                };
                let entry = |value: &str| -> String {
                    format!(
                        "{data} = {structs}.setEntry({data}, {ends}, {count}, {index}, {value})"
                    )
                };
                encode(&mut set);
                set.add_literal(entry(writer.as_str()));
                clear.add_literal(entry("null"));
                if let FieldPresence::Bit { offset: o, bit: b } = field.presence {
                    set.add_literal(set_bit(o, b, "true"));
                    clear.add_literal(set_bit(o, b, "false"));
                }
            }
        }
        let param_type: String = self.builder_type(file, stored.type_tag());
        let mut function: Function = if stored.is_optional() {
            self.gen_setter_signature(
                self.setter_name(name).as_str(),
                name,
                format!("{param_type}?").as_str(),
            )
            .with_statement(
                IfStatement::from(format!("{name} == null"))
                    .with_success_statements(clear)
                    .with_else_statements(set),
            )
        } else {
            let mut function: Function =
                self.gen_setter_signature(self.setter_name(name).as_str(), name, &param_type);
            for statement in Vec::from(set) {
                function.add_boxed_statement(statement);
            }
            function
        };
        function.add_comment(format!(" Sets the `{name}` field."));
        if stored.is_optional() {
            function.add_comment("");
            function.add_comment(" A `null` clears it.");
        }
        if stored.docs.is_deprecated() {
            self.add_deprecated(file, &mut function);
        }
        Some(function)
    }

    /// Gets the name of the setter of the field with the property `name`. (ex: `setX`)
    pub(crate) fn setter_name(&self, name: &str) -> String {
        let mut chars: std::str::Chars<'_> = name.chars();
        match chars.next() {
            Some(first) => format!("set{}{}", first.to_uppercase(), chars.as_str()),
            None => "set".to_string(),
        }
    }

    /// Gets the statement that sets the `primitive` `value` in the `bytes` at the `offset`.
    fn put_primitive(
        &self,
        file: &KotlinFile,
        primitive: Primitive,
        bytes: &str,
        offset: &str,
        value: &str,
    ) -> String {
        let (function, value): (&str, String) = match primitive {
            Primitive::Bool => ("putByte", format!("if ({value}) 1 else 0")),
            Primitive::U8 | Primitive::I8 => ("putByte", format!("{value}.toInt()")),
            Primitive::U16 | Primitive::I16 => ("putShort", format!("{value}.toInt()")),
            Primitive::U32 | Primitive::I32 => ("putInt", value.to_string()),
            Primitive::U64 | Primitive::I64 => ("putLong", value.to_string()),
            Primitive::F32 => ("putFloat", value.to_string()),
            Primitive::F64 => ("putDouble", value.to_string()),
            Primitive::Char => ("putChar", value.to_string()),
        };
        format!(
            "{}.{function}({bytes}, {offset}, {value})",
            file.rt("codec.Structs")
        )
    }
}

impl KotlinGenerator {
    //! Struct Builders

    /// Generates the class of the builder of a struct.
    fn gen_struct_builder(
        &self,
        file: &KotlinFile,
        type_dec: &TypeDec,
        encoders: &CodecConstants,
        layout: &StructLayout,
        fields: &[LaidField],
    ) -> Class {
        let locals: Locals = Locals::new(file);
        let native: String = self.native_name(file, type_dec);
        let mut class: Class = Class::from(file.type_name())
            .with_supertype(format!("{}<{native}>", file.rt("Source")));
        for field in fields {
            class.add_param(self.gen_builder_property(file, &field.stored));
        }
        let laid: Vec<(&StoredField, FieldLayout, FieldPresence)> = fields
            .iter()
            .map(|field: &LaidField| (&field.stored, field.layout, field.presence))
            .collect();
        class.add_function(self.gen_struct_encode(file, &locals, layout, &laid));
        class.add_function(self.gen_builder_encode(file));
        let properties: Vec<Property> = self.gen_codec_constants(encoders);
        if !properties.is_empty() {
            let mut companion: Object = Object::default();
            for property in properties {
                companion.add_property(property);
            }
            class.set_companion(companion);
        }
        class
    }

    /// Generates the property of a builder that holds the value of the `field`.
    ///
    /// # Note
    /// - An optional field is absent by default.
    pub(crate) fn gen_builder_property(&self, file: &KotlinFile, field: &StoredField) -> Property {
        let builder_type: String = self.builder_type(file, field.type_tag());
        let mut property: Property = if field.is_optional() {
            Property::from(Var::from((field.name(), format!("{builder_type}?"))))
                .with_initializer("null")
        } else {
            Property::from(Var::from((field.name(), builder_type)))
        };
        let fallback: String = format!("The `{}` field.", field.field.schema_name);
        self.add_member_docs(file, &mut property, &field.docs, fallback.as_str());
        property
    }
}
