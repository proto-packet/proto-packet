use crate::java::{JavaGenerator, Locals, StoredField, ValueKind};
use crate::jvm::{CodecConstants, Form, JvmField, JvmFile, JvmNames};
use crate::{
    Docs, FieldLayout, FieldPresence, GenError, StructBit, StructLayout, upper_snake_case,
};
use code_gen::java::{
    Access, Class, Constructor, Function, IfStatement, Modifier, Signature, SwitchCase,
    SwitchStatement, Var, WhileLoop, WithAccess, WithAnnotations, WithComments, WithConstructors,
    WithFields, WithFunctions, WithImplements, WithModifiers, WithResult, WithVarParams,
};
use code_gen::{Block, WithStatements};
use proto_packet_tree::{ModPath, Struct, StructField, TypeDec, TypeTag};

/// A field of a struct, with its layout.
pub(crate) struct LaidField<'a> {
    /// The field.
    pub(crate) stored: StoredField<'a>,

    /// The kind of its value.
    pub(crate) kind: ValueKind,

    /// The layout of its value.
    pub(crate) layout: FieldLayout,

    /// The layout of its presence.
    pub(crate) presence: FieldPresence,
}

impl JavaGenerator {
    //! Struct

    /// Generates the class of the `structure`.
    pub(crate) fn gen_struct(
        &self,
        file: &JvmFile<'_>,
        mod_path: &ModPath,
        type_dec: &TypeDec,
        structure: &Struct,
    ) -> Result<Class, GenError> {
        let locals: Locals = Locals::new(file);
        let constants: CodecConstants = CodecConstants::default();
        let layout: StructLayout = StructLayout::new(file.context().layout(), structure);
        let fields: Vec<LaidField<'_>> = self.laid_fields(
            file,
            mod_path,
            structure,
            &layout,
            |field: &JvmField<'_>| {
                let hint: String = upper_snake_case(field.camel());
                self.value_kind(file, &constants, hint.as_str(), field.type_tag)
            },
        )?;

        let name: &str = file.type_name();
        let mut class: Class = Class::from(name)
            .with_access(Access::Public)
            .with_modifier(Modifier::Final)
            .with_implements(file.rt("Packet"))
            .with_implements(format!("Comparable<{name}>"))
            .with_implements(self.form_name(file, type_dec, Form::View))
            .with_implements(self.form_name(file, type_dec, Form::ViewMut));
        let size: String = if layout.is_fixed_size() {
            layout.size().to_string()
        } else {
            format!("{}.VARIABLE", file.rt("codec.Codec"))
        };
        class.add_field(self.gen_codec_field(
            file,
            format!(
                "{}.struct({size}, {name}::decode, {}::validate, {name}::readJson)",
                file.rt("codec.Named"),
                self.form_name(file, type_dec, Form::Ref)
            ),
        ));
        for field in self.gen_codec_constants(&constants) {
            class.add_field(field);
        }
        for field in &fields {
            for java_field in self.gen_stored_fields(file, &field.stored) {
                class.add_field(java_field);
            }
        }
        for constructor in self.gen_struct_constructors(file, &fields) {
            class.add_constructor(constructor);
        }
        for field in &fields {
            for function in self.gen_field_functions(file, &field.stored, "struct") {
                class.add_function(function);
            }
            for function in self.gen_element_setters(file, &field.stored, None) {
                class.add_function(function);
            }
        }
        class.add_function(self.gen_struct_encode(file, &locals, &layout, &fields));
        class.add_function(self.gen_decode_all(file, &locals));
        class.add_function(self.gen_struct_decode(file, &locals, &layout, &fields));
        class.add_function(self.gen_struct_write_json(file, &locals, &fields));
        class.add_function(self.gen_from_json(file, &locals));
        class.add_function(self.gen_struct_read_json(file, &locals, &fields));
        let pairs: Vec<(StoredField<'_>, ValueKind)> = fields
            .into_iter()
            .map(|field: LaidField<'_>| (field.stored, field.kind))
            .collect();
        class.add_function(self.gen_struct_compare(file, &locals, &pairs));
        class.add_function(self.gen_equals(file, &locals, &pairs, &[]));
        class.add_function(self.gen_hash_code(&locals, &pairs, &[]));
        class.add_function(self.gen_to_string(file, &locals, &pairs, &[]));
        self.add_type_docs(file, &mut class, type_dec, &[]);
        Ok(class)
    }

    /// Gets the fields of the `structure` with their `layout`, and the kinds the `kind` function
    /// gives.
    pub(crate) fn laid_fields<'a, F>(
        &self,
        file: &JvmFile<'_>,
        mod_path: &ModPath,
        structure: &'a Struct,
        layout: &StructLayout,
        kind: F,
    ) -> Result<Vec<LaidField<'a>>, GenError>
    where
        F: Fn(&JvmField<'a>) -> ValueKind,
    {
        let java_fields: Vec<JvmField<'a>> =
            self.struct_fields(file.context(), mod_path, structure)?;
        Ok(java_fields
            .into_iter()
            .zip(structure.fields())
            .enumerate()
            .map(
                |(index, (field, schema_field)): (usize, (JvmField<'a>, &'a StructField))| {
                    LaidField {
                        kind: kind(&field),
                        stored: StoredField {
                            field,
                            docs: Docs::of_member(schema_field),
                        },
                        layout: layout.fields()[index],
                        presence: layout.presences()[index],
                    }
                },
            )
            .collect())
    }

    /// Generates the public constructor of the required `fields`, and the private one to decode.
    fn gen_struct_constructors(
        &self,
        file: &JvmFile<'_>,
        fields: &[LaidField],
    ) -> Vec<Constructor> {
        let required: Vec<&LaidField> = fields
            .iter()
            .filter(|field: &&LaidField| !field.stored.field.is_optional)
            .collect();
        let mut constructor: Constructor =
            Constructor::from(file.type_name()).with_access(Access::Public);
        if required.is_empty() {
            constructor.add_comment(" Creates a struct with every field absent.");
            return vec![constructor];
        }
        constructor.add_comment(" Creates a struct with its required fields.");
        constructor.add_comment("");
        for field in &required {
            let name: &str = field.stored.field.name.as_str();
            let value_type: String = self.param_type(file, field.stored.field.type_tag);
            constructor.add_param(Var::from((name, value_type.as_str())));
            constructor.add_comment(format!(" @param {name} the value of {{@code {name}}}"));
            self.add_set_statements(file, &mut constructor, &field.stored, name);
        }
        vec![
            constructor,
            Constructor::from(file.type_name()).with_access(Access::Private),
        ]
    }
}

impl JavaGenerator {
    //! Struct: Encoding

    /// Gets the offset expression of the `offset` from the `start`.
    pub(crate) fn offset(&self, start: &str, offset: usize) -> String {
        if offset == 0 {
            start.to_string()
        } else {
            format!("{start} + {offset}")
        }
    }

    /// Generates the `encodeTo` function of a struct.
    pub(crate) fn gen_struct_encode(
        &self,
        file: &JvmFile<'_>,
        locals: &Locals,
        layout: &StructLayout,
        fields: &[LaidField],
    ) -> Function {
        let writer: &str = locals.writer.as_str();
        let mut function: Function = self
            .gen_encode_signature(file, locals)
            .with_semi(format!("{writer}.enter()"));
        for field in fields {
            let FieldLayout::Bytes { size, .. } = field.layout else {
                continue;
            };
            let stored: String = field.stored.stored("this");
            let encode: String = self.encode_value(&field.kind, stored.as_str(), writer);
            match field.presence {
                FieldPresence::Zero => function.add_semi(format!(
                    "{writer}.writeShort({stored} == null ? 0 : {stored}.tagNumber())"
                )),
                FieldPresence::Bit { .. } if field.stored.primitive().is_none() => {
                    let check: IfStatement = IfStatement::from(format!("{stored} != null"))
                        .with_success_statements(Block::default().with_semi(encode))
                        .with_else_statements(
                            Block::default().with_semi(format!("{writer}.writeZeros({size})")),
                        );
                    function.add_statement(check);
                }
                _ => function.add_semi(encode),
            }
        }
        for bits in layout.bits() {
            let mut terms: Vec<String> = bits
                .into_iter()
                .map(|bit: StructBit| self.bit_term(&fields[bit.field()].stored, bit))
                .collect();
            let byte: String = if terms.len() == 1 {
                terms
                    .remove(0)
                    .trim_start_matches('(')
                    .trim_end_matches(')')
                    .to_string()
            } else {
                terms.join(" | ")
            };
            function.add_semi(format!("{writer}.writeByte({byte})"));
        }
        let tail: Vec<&LaidField> = fields
            .iter()
            .filter(|field: &&LaidField| matches!(field.layout, FieldLayout::Tail { .. }))
            .collect();
        let ends: String = file.local("ends");
        if layout.ends_count() > 0 {
            function.add_semi(format!(
                "int {ends} = {writer}.reserve({})",
                4 * layout.ends_count()
            ));
        }
        for (index, field) in tail.into_iter().enumerate() {
            if index > 0 {
                function.add_semi(format!("{writer}.setEnd({ends}, {})", index - 1));
            }
            let stored: String = field.stored.stored("this");
            let encode: String = self.encode_value(&field.kind, stored.as_str(), writer);
            if field.stored.field.is_optional {
                function.add_statement(
                    IfStatement::from(format!("{stored} != null"))
                        .with_success_statements(Block::default().with_semi(encode)),
                );
            } else {
                function.add_semi(encode);
            }
        }
        function.with_semi(format!("{writer}.exit()"))
    }

    /// Gets the term of the `bit` of the `field`, in its byte of the bits.
    pub(crate) fn bit_term(&self, field: &StoredField, bit: StructBit) -> String {
        let value: String = if bit.is_presence() {
            field.is_present("this")
        } else {
            field.stored("this")
        };
        format!("({value} ? {} : 0)", 1 << bit.bit())
    }
}

impl JavaGenerator {
    //! Struct: Decoding

    /// Generates the static `decode` function of a struct.
    fn gen_struct_decode(
        &self,
        file: &JvmFile<'_>,
        locals: &Locals,
        layout: &StructLayout,
        fields: &[LaidField],
    ) -> Function {
        let bytes: &str = locals.bytes.as_str();
        let start: &str = locals.start.as_str();
        let end: &str = locals.end.as_str();
        let value: &str = locals.value.as_str();
        let below: String = locals.below();
        let read: String = file.rt("codec.Read");
        let check_size: &str = if layout.is_fixed_size() {
            "checkSize"
        } else {
            "checkMinSize"
        };
        let mut function: Function = self
            .gen_decode_signature(file, locals)
            .with_semi(format!("{read}.checkLevels({})", locals.levels))
            .with_semi(format!(
                "{read}.{check_size}({start}, {end}, {})",
                layout.size()
            ))
            .with_semi(format!("{0} {value} = new {0}()", file.type_name()));
        let bit = |offset: usize, bit: u8| -> String {
            format!("{read}.bit({bytes}, {}, {bit})", self.offset(start, offset))
        };
        for field in fields {
            let target: String = field.stored.stored(value);
            match (field.layout, field.presence) {
                (FieldLayout::Bytes { offset, size }, presence) => {
                    let at: String = self.offset(start, offset);
                    let until: String = self.offset(start, offset + size);
                    let decode: String = self.decode_value(
                        file,
                        &field.kind,
                        bytes,
                        at.as_str(),
                        until.as_str(),
                        below.as_str(),
                    );
                    let set: String = format!("{target} = {decode}");
                    match presence {
                        FieldPresence::Required => function.add_semi(set),
                        FieldPresence::Zero => function.add_statement(
                            IfStatement::from(format!("{read}.u16({bytes}, {at}) != 0"))
                                .with_success_statements(Block::default().with_semi(set)),
                        ),
                        FieldPresence::Bit { offset: o, bit: b } => {
                            let mut present: Block = Block::default().with_semi(set);
                            let condition: String = if field.stored.has_flag() {
                                let has: String = format!("{value}.{}", field.stored.field.has());
                                function.add_semi(format!("{has} = {}", bit(o, b)));
                                present.add_semi(format!("{has} = true"));
                                has
                            } else {
                                bit(o, b)
                            };
                            let absent: Block = Block::default()
                                .with_semi(format!("{read}.checkAbsent({bytes}, {at}, {size})"));
                            function.add_statement(
                                IfStatement::from(condition)
                                    .with_success_statements(present)
                                    .with_else_statements(absent),
                            );
                        }
                        FieldPresence::Empty => unreachable!("a variant is never fixed-size"),
                    }
                }
                (FieldLayout::Bit { offset, bit: b }, FieldPresence::Bit { offset: o, bit: p }) => {
                    let has: String = format!("{value}.{}", field.stored.field.has());
                    function.add_semi(format!("{has} = {}", bit(o, p)));
                    function.add_statement(
                        IfStatement::from(has)
                            .with_success_statements(
                                Block::default()
                                    .with_semi(format!("{target} = {}", bit(offset, b))),
                            )
                            .with_else_statements(Block::default().with_semi(format!(
                                "{read}.checkAbsentBit({bytes}, {}, {b})",
                                self.offset(start, offset)
                            ))),
                    );
                }
                (FieldLayout::Bit { offset, bit: b }, _) => {
                    function.add_semi(format!("{target} = {}", bit(offset, b)));
                }
                (FieldLayout::Tail { .. }, _) => {}
            }
        }
        if let Some((offset, used)) = layout.partial_bits_byte() {
            function.add_semi(format!(
                "{read}.checkBitPadding({bytes}, {}, {used})",
                self.offset(start, offset)
            ));
        }
        self.add_struct_tail_decode(file, locals, layout, fields, &mut function);
        function.with_semi(format!("return {value}"))
    }

    /// Adds the statements that decode the tail fields of a struct to the `function`.
    fn add_struct_tail_decode(
        &self,
        file: &JvmFile<'_>,
        locals: &Locals,
        layout: &StructLayout,
        fields: &[LaidField],
        function: &mut Function,
    ) {
        let bytes: &str = locals.bytes.as_str();
        let start: &str = locals.start.as_str();
        let end: &str = locals.end.as_str();
        let value: &str = locals.value.as_str();
        let below: String = locals.below();
        let read: String = file.rt("codec.Read");
        let ends: String = file.local("ends");
        let entry_start: String = file.local("entryStart");
        let entry_end: String = file.local("entryEnd");
        let tail: Vec<&LaidField> = fields
            .iter()
            .filter(|field: &&LaidField| matches!(field.layout, FieldLayout::Tail { .. }))
            .collect();
        if tail.is_empty() {
            return;
        }
        let count: usize = layout.ends_count();
        if count > 0 {
            function.add_semi(format!(
                "int {ends} = {}",
                self.offset(start, layout.ends_offset())
            ));
            function.add_semi(format!("int {entry_start} = {ends} + {}", 4 * count));
        } else {
            function.add_semi(format!(
                "int {entry_start} = {}",
                self.offset(start, layout.ends_offset())
            ));
        }
        for (index, field) in tail.into_iter().enumerate() {
            let entry_end_value: String = if index < count {
                format!("{read}.end({bytes}, {ends}, {index}, {entry_start}, {end})")
            } else {
                end.to_string()
            };
            if index == 0 {
                function.add_semi(format!("int {entry_end} = {entry_end_value}"));
            } else {
                function.add_semi(format!("{entry_start} = {entry_end}"));
                function.add_semi(format!("{entry_end} = {entry_end_value}"));
            }
            let decode: String = self.decode_value(
                file,
                &field.kind,
                bytes,
                entry_start.as_str(),
                entry_end.as_str(),
                below.as_str(),
            );
            let set: String = format!("{} = {decode}", field.stored.stored(value));
            match field.presence {
                FieldPresence::Required => function.add_semi(set),
                FieldPresence::Bit { offset, bit } => function.add_statement(
                    IfStatement::from(format!(
                        "{read}.bit({bytes}, {}, {bit})",
                        self.offset(start, offset)
                    ))
                    .with_success_statements(Block::default().with_semi(set))
                    .with_else_statements(Block::default().with_semi(format!(
                        "{read}.checkAbsentEntry({entry_start}, {entry_end})"
                    ))),
                ),
                FieldPresence::Empty => function.add_statement(
                    IfStatement::from(format!("{entry_start} != {entry_end}"))
                        .with_success_statements(Block::default().with_semi(set)),
                ),
                FieldPresence::Zero => unreachable!("an enum is never in the tail"),
            }
        }
    }
}

impl JavaGenerator {
    //! Struct: JSON

    /// Generates the `writeJson` function of a struct or a message.
    pub(crate) fn gen_fields_write_json<'a, I>(
        &self,
        file: &JvmFile<'_>,
        locals: &Locals,
        fields: I,
        extra: Option<String>,
    ) -> Function
    where
        I: Iterator<Item = (&'a StoredField<'a>, &'a ValueKind)>,
    {
        let writer: &str = locals.writer.as_str();
        let mut function: Function = self
            .gen_write_json_signature(file, locals)
            .with_semi(format!("{writer}.beginObject()"));
        for (field, kind) in fields {
            let stored: String = field.stored("this");
            let name: String = format!("{writer}.name(\"{}\")", field.field.schema_name);
            let write: String =
                self.write_json_value(file, kind, field.field.type_tag, stored.as_str(), writer);
            if field.field.is_optional {
                function.add_statement(
                    IfStatement::from(field.is_present("this"))
                        .with_success_statements(Block::default().with_semi(name).with_semi(write)),
                );
            } else {
                function.add_semi(name);
                function.add_semi(write);
            }
        }
        if let Some(extra) = extra {
            function.add_semi(extra);
        }
        function.with_semi(format!("{writer}.endObject()"))
    }

    /// Generates the `writeJson` function of a struct.
    fn gen_struct_write_json(
        &self,
        file: &JvmFile<'_>,
        locals: &Locals,
        fields: &[LaidField],
    ) -> Function {
        self.gen_fields_write_json(
            file,
            locals,
            fields
                .iter()
                .map(|field: &LaidField| (&field.stored, &field.kind)),
            None,
        )
    }

    /// Gets the switch case that reads the JSON value of the optional `field`.
    ///
    /// # Note
    /// - A `null` is an absent value, unless the type of a value is optional.
    pub(crate) fn gen_optional_json_case(
        &self,
        file: &JvmFile<'_>,
        locals: &Locals,
        field: &StoredField,
        kind: &ValueKind,
        mask: &str,
        bit: usize,
    ) -> SwitchCase {
        let reader: &str = locals.reader.as_str();
        let value: &str = locals.value.as_str();
        let json: String = file.rt("codec.Json");
        let read: String = self.read_json_value(file, kind, field.field.type_tag, reader);
        let mark: String = format!(
            "{mask} = {json}.seen({reader}, {}, {mask}, 1L << {bit})",
            locals.name
        );
        let mut case: SwitchCase =
            SwitchCase::from(format!("\"{}\"", field.field.schema_name)).with_semi(mark);
        if matches!(
            field.field.type_tag,
            proto_packet_tree::TypeTag::Option { .. }
        ) {
            case.add_semi(format!("{} = {read}", field.stored(value)));
            if field.has_flag() {
                case.add_semi(format!("{value}.{} = true", field.field.has()));
            }
            return case;
        }
        let mut set: Block =
            Block::default().with_semi(format!("{} = {read}", field.stored(value)));
        if field.has_flag() {
            set.add_semi(format!("{value}.{} = true", field.field.has()));
        }
        case.with_statement(
            IfStatement::from(format!(
                "{reader}.peek() == {}.Token.NULL",
                file.rt("json.JsonReader")
            ))
            .with_success_statements(Block::default().with_semi(format!("{reader}.nextNull()")))
            .with_else_statements(set),
        )
    }

    /// Gets the statement that reads the JSON array of a struct's `fields`, and returns the value.
    ///
    /// # Note
    /// - The array has an element for each field, in the order they are declared.
    /// - A `null` is an absent value, unless the type of a value is optional.
    fn gen_struct_read_json_array(
        &self,
        file: &JvmFile<'_>,
        locals: &Locals,
        fields: &[LaidField],
    ) -> IfStatement {
        let reader: &str = locals.reader.as_str();
        let value: &str = locals.value.as_str();
        let token: String = file.rt("json.JsonReader");
        let mut block: Block = Block::default().with_semi(format!("{reader}.beginArray()"));
        for field in fields {
            let stored: &StoredField = &field.stored;
            block.add_semi(format!(
                "{}.element({reader}, \"{}\")",
                file.rt("codec.Json"),
                stored.field.schema_name
            ));
            let read: String =
                self.read_json_value(file, &field.kind, stored.field.type_tag, reader);
            let set: String = format!("{} = {read}", stored.stored(value));
            if !stored.field.is_optional {
                block.add_semi(set);
                continue;
            }
            if let (ValueKind::Codec(codec), TypeTag::Option { .. }) =
                (&field.kind, stored.field.type_tag)
            {
                block.add_semi(format!(
                    "{} = {}.option({codec}).readJson({reader}).orElse(null)",
                    stored.stored(value),
                    file.rt("codec.Containers")
                ));
                continue;
            }
            let mut set: Block = Block::default().with_semi(set);
            if stored.has_flag() {
                set.add_semi(format!("{value}.{} = true", stored.field.has()));
            }
            block.add_statement(
                IfStatement::from(format!("{reader}.peek() == {token}.Token.NULL"))
                    .with_success_statements(
                        Block::default().with_semi(format!("{reader}.nextNull()")),
                    )
                    .with_else_statements(set),
            );
        }
        block.add_semi(format!("{reader}.endArray()"));
        block.add_semi(format!("{reader}.exit()"));
        block.add_semi(format!("return {value}"));
        IfStatement::from(format!("{reader}.peek() == {token}.Token.BEGIN_ARRAY"))
            .with_success_statements(block)
    }

    /// Generates the static `readJson` function of a struct.
    ///
    /// # Note
    /// - A struct is read from a JSON object by field name, or from a JSON array of its fields.
    fn gen_struct_read_json(
        &self,
        file: &JvmFile<'_>,
        locals: &Locals,
        fields: &[LaidField],
    ) -> Function {
        let reader: &str = locals.reader.as_str();
        let value: &str = locals.value.as_str();
        let name: &str = locals.name.as_str();
        let json: String = file.rt("codec.Json");
        let mut function: Function = self
            .gen_read_json_signature(file, locals)
            .with_semi(format!("{reader}.enter()"))
            .with_semi(format!("{0} {value} = new {0}()", file.type_name()))
            .with_statement(self.gen_struct_read_json_array(file, locals, fields))
            .with_semi(format!("{reader}.beginObject()"));
        let seen = |index: usize| -> String { file.local(format!("seen{}", index / 64).as_str()) };
        for mask in 0..fields.len().div_ceil(64) {
            function.add_semi(format!("long {} = 0", seen(mask * 64)));
        }
        let mut switch: SwitchStatement = SwitchStatement::from(name);
        for (index, field) in fields.iter().enumerate() {
            let stored: &StoredField = &field.stored;
            let mask: String = seen(index);
            if stored.field.is_optional {
                switch.add_switch_case(self.gen_optional_json_case(
                    file,
                    locals,
                    stored,
                    &field.kind,
                    mask.as_str(),
                    index % 64,
                ));
            } else {
                let read: String =
                    self.read_json_value(file, &field.kind, stored.field.type_tag, reader);
                switch.add_switch_case(
                    SwitchCase::from(format!("\"{}\"", stored.field.schema_name))
                        .with_semi(format!(
                            "{mask} = {json}.seen({reader}, {name}, {mask}, 1L << {})",
                            index % 64
                        ))
                        .with_semi(format!("{} = {read}", stored.stored(value))),
                );
            }
        }
        switch.add_switch_case(SwitchCase::default().with_semi(format!("{reader}.skipValue()")));
        let body: Block = if fields.is_empty() {
            Block::default()
                .with_semi(format!("{reader}.nextName()"))
                .with_semi(format!("{reader}.skipValue()"))
        } else {
            Block::default()
                .with_semi(format!("String {name} = {reader}.nextName()"))
                .with_statement(switch)
        };
        let mut loop_: WhileLoop = WhileLoop::from(format!("{reader}.hasNext()"));
        for statement in Vec::from(body) {
            loop_.add_boxed_statement(statement);
        }
        function.add_statement(loop_);
        function.add_semi(format!("{reader}.endObject()"));
        for (index, field) in fields.iter().enumerate() {
            if !field.stored.field.is_optional {
                function.add_statement(
                    IfStatement::from(format!("({} & 1L << {}) == 0", seen(index), index % 64))
                        .with_success_statements(Block::default().with_semi(format!(
                            "throw {json}.missingField({reader}, \"{}\")",
                            field.stored.field.schema_name
                        ))),
                );
            }
        }
        function
            .with_semi(format!("{reader}.exit()"))
            .with_semi(format!("return {value}"))
    }
}

impl JavaGenerator {
    //! Struct: Order

    /// Generates the `compareTo` function of a struct, which compares its fields in order.
    ///
    /// # Note
    /// - An absent value is before a present one.
    fn gen_struct_compare(
        &self,
        file: &JvmFile<'_>,
        locals: &Locals,
        fields: &[(StoredField, ValueKind)],
    ) -> Function {
        let other: &str = locals.other.as_str();
        let order: &str = locals.order.as_str();
        let mut function: Function = Function::from(
            Signature::from("compareTo")
                .with_result("int")
                .with_param(Var::from((other, file.type_name()))),
        )
        .with_access(Access::Public)
        .with_annotation("Override");
        if fields.is_empty() {
            return function.with_semi("return 0");
        }
        function.add_semi(format!("int {order}"));
        let return_order = || -> IfStatement {
            IfStatement::from(format!("{order} != 0"))
                .with_success_statements(Block::default().with_semi(format!("return {order}")))
        };
        for (field, kind) in fields {
            let a: String = field.stored("this");
            let b: String = field.stored(other);
            let compare: String =
                self.compare_values(file, kind, field.field.type_tag, a.as_str(), b.as_str());
            if field.has_flag() {
                let has: String = field.field.has();
                function.add_semi(format!(
                    "{order} = Boolean.compare(this.{has}, {other}.{has})"
                ));
                function.add_statement(return_order());
            } else if field.field.is_optional {
                function.add_semi(format!(
                    "{order} = Boolean.compare({a} != null, {b} != null)"
                ));
                function.add_statement(
                    IfStatement::from(format!("{order} == 0 && {a} != null"))
                        .with_success_statements(
                            Block::default().with_semi(format!("{order} = {compare}")),
                        ),
                );
                function.add_statement(return_order());
                continue;
            }
            function.add_semi(format!("{order} = {compare}"));
            function.add_statement(return_order());
        }
        function.with_semi("return 0")
    }
}
