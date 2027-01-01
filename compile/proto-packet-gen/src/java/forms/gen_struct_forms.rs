use crate::java::{
    FieldGetters, Getter, JavaGenerator, LaidField, Locals, Primitive, Rewrite, ValueKind,
};
use crate::jvm::{CodecConstants, Form, JvmCodecs, JvmField, JvmFile, JvmNames};
use crate::{FieldLayout, FieldPresence, GenError, StructLayout};
use code_gen::WithStatements;
use code_gen::java::{
    Access, Class, Constructor, Field, Function, Interface, Modifier, Signature, SignatureDec, Var,
    WithAccess, WithComments, WithConstructors, WithFields, WithFunctions, WithImplements,
    WithModifiers, WithVarParams,
};
use proto_packet_tree::{ModPath, Struct, TypeDec, TypeTag};

/// Where the bytes of the fields of a struct are, in a form.
#[derive(Copy, Clone)]
enum Bytes {
    /// At the start of a byte array.
    Array,

    /// At the `start` of a range of a byte array.
    Range,
}

impl Bytes {
    //! Offsets

    /// Gets the expression of the `offset` from the start of the struct.
    fn at(self, offset: usize) -> String {
        match self {
            Self::Array => offset.to_string(),
            Self::Range if offset == 0 => "this.start".to_string(),
            Self::Range => format!("this.start + {offset}"),
        }
    }

    /// Gets the expression of the `offset` from the start of the struct, plus the `term`.
    fn at_plus(self, offset: usize, term: String) -> String {
        match self {
            Self::Array if offset == 0 => term,
            _ => format!("{} + {term}", self.at(offset)),
        }
    }
}

impl JavaGenerator {
    //! Struct Forms

    /// Generates the code of the `form` of the `structure`.
    pub(crate) fn gen_struct_form(
        &self,
        file: &JvmFile<'_>,
        mod_path: &ModPath,
        type_dec: &TypeDec,
        structure: &Struct,
        form: Form,
    ) -> Result<String, GenError> {
        let layout: StructLayout = StructLayout::new(file.context().layout(), structure);
        let native: String = self.native_name(file, type_dec);
        let constants: CodecConstants = CodecConstants::default();
        let viewers: CodecConstants = CodecConstants::with_suffix(Self::VIEWER_FIELD);
        let encoders: CodecConstants = CodecConstants::with_suffix("ENCODER");
        let fields: Vec<LaidField<'_>> = self.laid_fields(
            file,
            mod_path,
            structure,
            &layout,
            |field: &JvmField<'_>| {
                let hint: String = crate::upper_snake_case(field.camel());
                if form == Form::Builder {
                    self.builder_kind(file, &encoders, hint.as_str(), field.type_tag)
                } else {
                    ValueKind::String
                }
            },
        )?;
        let code: String = match form {
            Form::View => {
                let getters: Vec<Getter> = fields
                    .iter()
                    .flat_map(|field: &LaidField| {
                        self.field_getters(file, &field.stored, true).into_vec()
                    })
                    .collect();
                let interface: Interface =
                    self.gen_view_interface(file, "Source", &native, &getters);
                self.form_code(file, interface, type_dec, &self.view_summary(&native))
            }
            Form::Ref => {
                let locals: Locals = Locals::new(file);
                let getters: Vec<Getter> = self.struct_ref_getters(file, &viewers, &fields);
                let validate: Function =
                    self.gen_struct_validate(file, &locals, &constants, &layout, &fields);
                let class: Class =
                    self.gen_ref_class(file, type_dec, &constants, &viewers, &getters, validate);
                let summary: Vec<String> = vec![format!(
                    " A ref of a {{@link {native}}}: a view of its checked bytes, which reads a \
                     field when it is used."
                )];
                self.form_code(file, class, type_dec, &summary)
            }
            Form::ViewMut => {
                let interface: Interface = self.gen_struct_view_mut(file, type_dec, &fields);
                let summary: Vec<String> = vec![
                    format!(
                        " The setters of the fixed-size fields of a {{@link {native}}}, which the \
                         struct, its mut and its buf share."
                    ),
                    "".to_string(),
                    " <p>A field of a variable size has no setter here, since a mut can't resize \
                     its bytes."
                        .to_string(),
                ];
                self.form_code(file, interface, type_dec, &summary)
            }
            Form::Buf => {
                let getters: Vec<Getter> = self.struct_delegate_getters(file, &fields);
                let mut class: Class = self.gen_buf_class(file, type_dec, &getters);
                class.add_implements(self.form_name(file, type_dec, Form::ViewMut));
                for field in &fields {
                    for function in self.gen_struct_setters(file, &encoders, field, Bytes::Array) {
                        class.add_function(function);
                    }
                    for function in self.gen_struct_element_setters(file, field, Bytes::Array) {
                        class.add_function(function);
                    }
                }
                self.add_buf_functions(file, type_dec, &mut class);
                for constant in self.gen_codec_constants(&encoders) {
                    class.add_field(constant);
                }
                let summary: Vec<String> = vec![format!(
                    " A buf of a {{@link {native}}}: its bytes, which its setters rewrite."
                )];
                self.form_code(file, class, type_dec, &summary)
            }
            Form::Mut => {
                let class: Class = self.gen_struct_mut(file, type_dec, &encoders, &fields);
                let summary: Vec<String> = vec![
                    format!(
                        " A mut of a {{@link {native}}}: a view of its checked bytes in a buffer, \
                         which sets its fixed-size fields in place."
                    ),
                    "".to_string(),
                    " <p>A field of a variable size is read-only, since setting it would resize \
                     the buffer."
                        .to_string(),
                ];
                self.form_code(file, class, type_dec, &summary)
            }
            Form::Builder => {
                let class: Class =
                    self.gen_struct_builder(file, type_dec, &encoders, &layout, &fields);
                let summary: Vec<String> = vec![format!(
                    " A builder of a {{@link {native}}}, which encodes its fields without creating \
                     the struct."
                )];
                self.form_code(file, class, type_dec, &summary)
            }
        };
        Ok(code)
    }
}

impl JavaGenerator {
    //! Struct Getters

    /// Gets the getters of a ref of a struct, which read the fields from its bytes.
    fn struct_ref_getters(
        &self,
        file: &JvmFile<'_>,
        viewers: &CodecConstants,
        fields: &[LaidField],
    ) -> Vec<Getter> {
        let read: String = file.rt("codec.Read");
        let range: String = file.local("range");
        let mut getters: Vec<Getter> = Vec::default();
        for field in fields {
            let hint: String = self.field_hint(&field.stored);
            let type_tag = field.stored.field.type_tag;
            let mut pre: Option<String> = None;
            let (start, end): (String, String) = match field.layout {
                FieldLayout::Bytes { offset, size } => {
                    (Bytes::Range.at(offset), Bytes::Range.at(offset + size))
                }
                FieldLayout::Bit { .. } => (String::default(), String::default()),
                FieldLayout::Tail { ends, count, index } => {
                    pre = Some(format!(
                        "long {range} = {}.entry(this.bytes, {}, {count}, {index}, this.end)",
                        file.rt("codec.Structs"),
                        Bytes::Range.at(ends)
                    ));
                    (
                        format!("{read}.rangeStart({range})"),
                        format!("{read}.rangeEnd({range})"),
                    )
                }
            };
            let (value, stored): (String, Option<String>) = match field.layout {
                FieldLayout::Bit { offset, bit } => {
                    let bit: String =
                        format!("{read}.bit(this.bytes, {}, {bit})", Bytes::Range.at(offset));
                    (bit.clone(), Some(bit))
                }
                _ => (
                    self.ref_value(
                        file,
                        viewers,
                        hint.as_str(),
                        type_tag,
                        ["this.bytes", start.as_str(), end.as_str()],
                    ),
                    field.stored.primitive().map(|primitive: Primitive| {
                        self.view_read(file, primitive, "this.bytes", start.as_str())
                    }),
                ),
            };
            let presence: Option<String> = match field.presence {
                FieldPresence::Required => None,
                FieldPresence::Bit { offset, bit } => Some(format!(
                    "{read}.bit(this.bytes, {}, {bit})",
                    Bytes::Range.at(offset)
                )),
                FieldPresence::Zero => Some(format!("{read}.u16(this.bytes, {start}) != 0")),
                FieldPresence::Empty => Some(format!("{start} != {end}")),
            };
            let getters_of: FieldGetters = self.field_getters(file, &field.stored, false);
            let with_pre = |getter: Getter, is_needed: bool| -> Getter {
                match &pre {
                    Some(pre) if is_needed => getter.with_semi(pre.as_str()),
                    _ => getter,
                }
            };
            let getter: Getter = with_pre(getters_of.getter, true);
            getters.push(match &presence {
                None => getter.with_semi(format!("return {value}")),
                Some(presence) => getter.with_semi(format!(
                    "return {presence} ? {optional}.of({value}) : {optional}.empty()",
                    optional = file.util("Optional")
                )),
            });
            if let (Some(has), Some(presence)) = (getters_of.has, &presence) {
                let is_needed: bool = field.presence == FieldPresence::Empty;
                getters.push(with_pre(has, is_needed).with_semi(format!("return {presence}")));
            }
            for getter in [getters_of.or_default, getters_of.raw]
                .into_iter()
                .flatten()
            {
                let stored: &str = stored.as_deref().expect("a number is a primitive");
                getters.push(getter.with_semi(format!("return {stored}")));
            }
        }
        getters
    }

    /// Gets the getters of a buf or a mut of a struct, which get the values from a ref.
    fn struct_delegate_getters(&self, file: &JvmFile<'_>, fields: &[LaidField]) -> Vec<Getter> {
        fields
            .iter()
            .flat_map(|field: &LaidField| self.field_getters(file, &field.stored, false).into_vec())
            .collect()
    }
}

impl JavaGenerator {
    //! Struct Setters

    /// Generates the setter and the clear function of the `field` of a buf or a mut.
    ///
    /// # Note
    /// - A field in the header is set in place, and a field in the tail rewrites the bytes after
    ///   it.
    /// - A mut has no setters of the tail.
    fn gen_struct_setters(
        &self,
        file: &JvmFile<'_>,
        encoders: &CodecConstants,
        field: &LaidField,
        bytes: Bytes,
    ) -> Vec<Function> {
        let structs: String = file.rt("codec.Structs");
        let java_field: &JvmField<'_> = &field.stored.field;
        let name: &str = java_field.name.as_str();
        let writer: String = Locals::new(file).writer_beside(name);
        let writer: &str = writer.as_str();
        let hint: String = self.field_hint(&field.stored);
        let kind: ValueKind = self.builder_kind(file, encoders, hint.as_str(), java_field.type_tag);
        let set_bit = |offset: usize, bit: u8, value: &str| -> String {
            format!(
                "{structs}.setBit(this.bytes, {}, {bit}, {value})",
                bytes.at(offset)
            )
        };
        let encode = |statements: &mut Vec<String>| {
            statements.push(self.new_writer(file, writer));
            statements.push(format!("{writer}.enter()"));
            let stored: String = match &kind {
                ValueKind::Primitive(primitive) => primitive.to_stored(file, name),
                _ => name.to_string(),
            };
            statements.push(self.encode_value(&kind, stored.as_str(), writer));
        };
        let mut set: Vec<String> = Vec::default();
        let mut clear: Vec<String> = Vec::default();
        match field.layout {
            FieldLayout::Bytes { offset, size } => {
                match &kind {
                    ValueKind::Primitive(primitive) => {
                        let stored: String = primitive.to_stored(file, name);
                        set.push(self.put_primitive(
                            file,
                            *primitive,
                            bytes.at(offset).as_str(),
                            stored.as_str(),
                        ));
                    }
                    _ => {
                        encode(&mut set);
                        set.push(format!(
                            "{structs}.put(this.bytes, {}, {writer})",
                            bytes.at(offset)
                        ));
                    }
                }
                match field.presence {
                    FieldPresence::Bit { offset: o, bit: b } => {
                        set.push(set_bit(o, b, "true"));
                        clear.push(format!(
                            "{structs}.clear(this.bytes, {}, {size})",
                            bytes.at(offset)
                        ));
                        clear.push(set_bit(o, b, "false"));
                    }
                    FieldPresence::Zero => {
                        clear.push(format!(
                            "{structs}.putShort(this.bytes, {}, 0)",
                            bytes.at(offset)
                        ));
                    }
                    FieldPresence::Required | FieldPresence::Empty => {}
                }
            }
            FieldLayout::Bit { offset, bit } => {
                set.push(set_bit(offset, bit, name));
                if let FieldPresence::Bit { offset: o, bit: b } = field.presence {
                    set.push(set_bit(o, b, "true"));
                    clear.push(set_bit(offset, bit, "false"));
                    clear.push(set_bit(o, b, "false"));
                }
            }
            FieldLayout::Tail { ends, count, index } => {
                let Bytes::Array = bytes else {
                    return Vec::default();
                };
                let entry = |value: &str| -> String {
                    format!(
                        "this.bytes = {structs}.setEntry(this.bytes, {ends}, {count}, {index}, \
                         {value})"
                    )
                };
                encode(&mut set);
                set.push(entry(writer));
                clear.push(entry("null"));
                if let FieldPresence::Bit { offset: o, bit: b } = field.presence {
                    set.push(set_bit(o, b, "true"));
                    clear.push(set_bit(o, b, "false"));
                }
            }
        }
        let is_deprecated: bool = field.stored.docs.is_deprecated();
        let mut functions: Vec<Function> = Vec::default();
        for param_type in self.struct_setter_params(file, field) {
            let mut setter: Function = self.gen_setter_signature(
                java_field.function("set").as_str(),
                name,
                param_type.as_str(),
            );
            setter.add_comment(format!(" Sets {}.", self.doc_name(&field.stored)));
            setter.add_comment("");
            setter.add_comment(format!(" @param {name} the value"));
            for statement in &set {
                setter.add_semi(statement.as_str());
            }
            functions.push(self.deprecate_if(setter, is_deprecated));
        }
        if java_field.is_optional {
            let mut function: Function = Function::from(code_gen::java::Signature::from(
                java_field.function("clear"),
            ))
            .with_access(Access::Public);
            function.add_comment(format!(" Clears {}.", self.doc_name(&field.stored)));
            for statement in clear {
                function.add_semi(statement);
            }
            functions.push(self.deprecate_if(function, is_deprecated));
        }
        functions
    }

    /// Gets the types of the parameters of the setters of the `field` of a buf or a mut.
    ///
    /// # Note
    /// - A field in the header is set by a view mut, so its setter takes the native type too.
    /// - A struct has a setter of any form and one of the native type.
    /// - An array of structs has one setter of the native type, since both would erase the same.
    fn struct_setter_params(&self, file: &JvmFile<'_>, field: &LaidField) -> Vec<String> {
        let type_tag: &TypeTag = field.stored.field.type_tag;
        let builder: String = self.builder_param_type(file, type_tag);
        let native: String = self.param_type(file, type_tag);
        if builder == native || matches!(field.layout, FieldLayout::Tail { .. }) {
            vec![builder]
        } else if let TypeTag::Named(_) = type_tag {
            vec![builder, native]
        } else {
            vec![native]
        }
    }
}

impl JavaGenerator {
    //! Struct Element Setters

    /// Generates the element setters of the `field` of a buf or a mut.
    ///
    /// # Note
    /// - An element of an array in the header is set in place.
    /// - A field in the tail is written again, and a mut has no setters of the tail.
    fn gen_struct_element_setters(
        &self,
        file: &JvmFile<'_>,
        field: &LaidField,
        bytes: Bytes,
    ) -> Vec<Function> {
        match (field.layout, field.stored.field.type_tag) {
            (FieldLayout::Bytes { offset, size }, TypeTag::Array { .. }) => {
                let function: Function =
                    self.gen_header_element_setter(file, field, bytes, offset, size);
                vec![self.deprecate_if(function, field.stored.docs.is_deprecated())]
            }
            (FieldLayout::Tail { .. }, _) if matches!(bytes, Bytes::Array) => {
                let rewrite: Rewrite = self.struct_rewrite(file, field);
                self.gen_element_setters(file, &field.stored, Some(&rewrite))
            }
            _ => Vec::default(),
        }
    }

    /// Gets how a buf of a struct writes the `field` in the tail again with one element changed.
    fn struct_rewrite(&self, file: &JvmFile<'_>, field: &LaidField) -> Rewrite {
        let FieldLayout::Tail { ends, count, index } = field.layout else {
            unreachable!("the field is in the tail");
        };
        let structs: String = file.rt("codec.Structs");
        let writer: String = Locals::new(file).writer;
        let entry: String =
            format!("{structs}.entry(this.bytes, {ends}, {count}, {index}, this.bytes.length)");
        let set: String = format!(
            "this.bytes = {structs}.setEntry(this.bytes, {ends}, {count}, {index}, {writer})"
        );
        match field.presence {
            FieldPresence::Bit { offset, bit } => Rewrite {
                range: format!(
                    "{}.bit(this.bytes, {offset}, {bit}) ? {entry} : -1",
                    file.rt("codec.Read")
                ),
                set: vec![
                    set,
                    format!("{structs}.setBit(this.bytes, {offset}, {bit}, true)"),
                ],
            },
            _ => Rewrite {
                range: entry,
                set: vec![set],
            },
        }
    }

    /// Generates the setter of an element of the array `field` in the header, which sets it in place.
    ///
    /// # Note
    /// - The array is at the `offset` and has the `size`.
    fn gen_header_element_setter(
        &self,
        file: &JvmFile<'_>,
        field: &LaidField,
        bytes: Bytes,
        offset: usize,
        size: usize,
    ) -> Function {
        let TypeTag::Array { len, base } = field.stored.field.type_tag else {
            unreachable!("the field is an array");
        };
        let index: String = file.local("index");
        let value: String = Locals::new(file).value;
        let mut function: Function = self.gen_at_setter_start(file, &field.stored, base);
        function.add_semi(match field.presence {
            FieldPresence::Bit { offset: o, bit: b } => format!(
                "{}.checkIndex({}.bit(this.bytes, {}, {b}), {index}, {len})",
                file.rt("codec.Edits"),
                file.rt("codec.Read"),
                bytes.at(o)
            ),
            _ => format!("{}.checkIndex({index}, {len})", file.util("Objects")),
        });
        function.add_semi(match Primitive::of(base) {
            Some(Primitive::Bool) => format!(
                "{}.setBit(this.bytes, {}, {index} & 7, {value})",
                file.rt("codec.Structs"),
                bytes.at_plus(offset, format!("({index} >>> 3)"))
            ),
            Some(primitive) => {
                let element: String =
                    bytes.at_plus(offset, format!("{} * {index}", primitive.size()));
                let stored: String = primitive.to_stored(file, value.as_str());
                self.put_primitive(file, primitive, element.as_str(), stored.as_str())
            }
            None => format!(
                "{}.putElement(this.bytes, {}, {}, {value})",
                file.rt("codec.Edits"),
                bytes.at_plus(offset, format!("{} * {index}", size / len.get() as usize)),
                self.codec(file, base)
            ),
        });
        function
    }
}

impl JavaGenerator {
    //! Struct View Muts

    /// Generates the view mut interface of the struct with the `native` name.
    ///
    /// # Note
    /// - It has the setters of the fields in the header, which every form can set in place.
    /// - A setter takes the native type of the field.
    fn gen_struct_view_mut(
        &self,
        file: &JvmFile<'_>,
        type_dec: &TypeDec,
        fields: &[LaidField],
    ) -> Interface {
        let mut interface: Interface = Interface::from(file.type_name())
            .with_access(Access::Public)
            .with_extends(self.form_name(file, type_dec, Form::View));
        for field in fields {
            if let FieldLayout::Tail { .. } = field.layout {
                continue;
            }
            for signature in self.view_mut_signatures(file, field) {
                interface.add_signature_dec(signature);
            }
        }
        interface
    }

    /// Gets the signatures of the setters of the `field` in the header, in a view mut.
    fn view_mut_signatures(&self, file: &JvmFile<'_>, field: &LaidField) -> Vec<SignatureDec> {
        let java_field: &JvmField<'_> = &field.stored.field;
        let name: &str = java_field.name.as_str();
        let doc_name: String = self.doc_name(&field.stored);
        let param_type: String = self.param_type(file, java_field.type_tag);
        let mut signatures: Vec<SignatureDec> = vec![
            SignatureDec::from(
                Signature::from(java_field.function("set"))
                    .with_param(Var::from((name, param_type.as_str()))),
            )
            .with_comment(format!(" Sets {doc_name}."))
            .with_comment("")
            .with_comment(format!(" @param {name} the value")),
        ];
        if java_field.is_optional {
            signatures.push(
                SignatureDec::from(Signature::from(java_field.function("clear")))
                    .with_comment(format!(" Clears {doc_name}.")),
            );
        }
        if let TypeTag::Array { base, .. } = java_field.type_tag {
            let (signature, comments): (Signature, Vec<String>) =
                self.at_setter_signature(file, &field.stored, base);
            let mut signature: SignatureDec = SignatureDec::from(signature);
            for comment in comments {
                signature.add_comment(comment);
            }
            signatures.push(signature);
        }
        if field.stored.docs.is_deprecated() {
            for signature in &mut signatures {
                self.add_deprecated(signature);
            }
        }
        signatures
    }
}

impl JavaGenerator {
    //! Struct Muts

    /// Generates the class of the mut of a struct.
    fn gen_struct_mut(
        &self,
        file: &JvmFile<'_>,
        type_dec: &TypeDec,
        encoders: &CodecConstants,
        fields: &[LaidField],
    ) -> Class {
        let locals: Locals = Locals::new(file);
        let name: &str = file.type_name();
        let native: String = self.native_name(file, type_dec);
        let ref_name: String = self.form_name(file, type_dec, Form::Ref);
        let mut class: Class = Class::from(name)
            .with_access(Access::Public)
            .with_modifier(Modifier::Final)
            .with_implements(self.form_name(file, type_dec, Form::View))
            .with_implements(self.form_name(file, type_dec, Form::ViewMut));
        for field in ["bytes", "start", "end"] {
            let java_type: &str = if field == "bytes" { "byte[]" } else { "int" };
            class.add_field(
                Field::from((field, java_type))
                    .with_access(Access::Private)
                    .with_modifier(Modifier::Final),
            );
        }
        let mut constructor: Constructor = Constructor::from(name)
            .with_access(Access::Private)
            .with_param(Var::from((locals.bytes.as_str(), "byte[]")))
            .with_param(Var::from((locals.start.as_str(), "int")))
            .with_param(Var::from((locals.end.as_str(), "int")));
        constructor.add_semi(format!("this.bytes = {}", locals.bytes));
        constructor.add_semi(format!("this.start = {}", locals.start));
        constructor.add_semi(format!("this.end = {}", locals.end));
        class.add_constructor(constructor);
        class.add_function(self.gen_of_all(file, &locals, name, "mut"));
        class.add_function(
            self.gen_of_range(file, &locals, name, "mut")
                .with_semi(format!(
                    "{ref_name}.validate({}, {}, {}, {}.MAX_NESTED_LEVELS)",
                    locals.bytes,
                    locals.start,
                    locals.end,
                    file.rt("Packet")
                ))
                .with_semi(format!(
                    "return new {name}({}, {}, {})",
                    locals.bytes, locals.start, locals.end
                )),
        );
        class.add_function(self.gen_as_ref(file, type_dec, "this.bytes, this.start, this.end"));
        for function in self.gen_delegate_getters(&self.struct_delegate_getters(file, fields)) {
            class.add_function(function);
        }
        for field in fields {
            for function in self.gen_struct_setters(file, encoders, field, Bytes::Range) {
                class.add_function(function);
            }
            for function in self.gen_struct_element_setters(file, field, Bytes::Range) {
                class.add_function(function);
            }
        }
        for function in self.gen_view_functions(file, type_dec, &native, "this.bytes", true) {
            class.add_function(function);
        }
        for constant in self.gen_codec_constants(encoders) {
            class.add_field(constant);
        }
        class
    }
}

impl JavaGenerator {
    //! Struct Builders

    /// Generates the class of the builder of a struct.
    fn gen_struct_builder(
        &self,
        file: &JvmFile<'_>,
        type_dec: &TypeDec,
        encoders: &CodecConstants,
        layout: &StructLayout,
        fields: &[LaidField],
    ) -> Class {
        let locals: Locals = Locals::new(file);
        let name: &str = file.type_name();
        let native: String = self.native_name(file, type_dec);
        let mut class: Class = Class::from(name)
            .with_access(Access::Public)
            .with_modifier(Modifier::Final)
            .with_implements(format!("{}<{native}>", file.rt("Source")));
        for field in fields {
            for java_field in self.gen_builder_stored_fields(file, &field.stored) {
                class.add_field(java_field);
            }
        }
        let mut constructor: Constructor = Constructor::from(name).with_access(Access::Public);
        let required: Vec<&LaidField> = fields
            .iter()
            .filter(|field: &&LaidField| !field.stored.field.is_optional)
            .collect();
        if required.is_empty() {
            constructor.add_comment(" Creates a builder with every field absent.");
        } else {
            constructor.add_comment(" Creates a builder with the required fields.");
            constructor.add_comment("");
        }
        for field in &required {
            let field_name: &str = field.stored.field.name.as_str();
            let param_type: String = self.builder_param_type(file, field.stored.field.type_tag);
            constructor.add_param(Var::from((field_name, param_type.as_str())));
            constructor.add_comment(format!(
                " @param {field_name} the value of {{@code {field_name}}}"
            ));
            for statement in self.builder_set_statements(file, &field.stored, field_name) {
                constructor.add_semi(statement);
            }
        }
        class.add_constructor(constructor);
        for field in fields {
            for function in self.gen_builder_field_functions(file, &field.stored) {
                class.add_function(function);
            }
        }
        class.add_function(self.gen_struct_encode(file, &locals, layout, fields));
        class.add_function(self.gen_builder_encode(file));
        for constant in self.gen_codec_constants(encoders) {
            class.add_field(constant);
        }
        class
    }
}
