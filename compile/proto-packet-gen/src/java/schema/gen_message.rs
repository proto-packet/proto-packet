use crate::java::{JavaGenerator, Locals, StoredField, ValueKind};
use crate::jvm::{CodecConstants, Form, JvmCodecs, JvmField, JvmFile, JvmNames};
use crate::{Docs, GenError, upper_snake_case};
use code_gen::java::{
    Access, Class, Constructor, Field, Function, IfStatement, Modifier, Signature, SwitchCase,
    SwitchStatement, Var, WhileLoop, WithAccess, WithAnnotations, WithComments, WithConstructors,
    WithFields, WithFunctions, WithImplements, WithModifiers, WithResult, WithVarParams,
};
use code_gen::{Block, WithStatements};
use proto_packet_tree::{Message, MessageField, ModPath, TypeDec};

/// The largest tag number with a bit in the tag bits of a message.
const BITS_TAG_NUMBERS: u16 = 64;

impl JavaGenerator {
    //! Message

    /// Generates the class of the `message`.
    pub(crate) fn gen_message(
        &self,
        file: &JvmFile<'_>,
        mod_path: &ModPath,
        type_dec: &TypeDec,
        message: &Message,
    ) -> Result<Class, GenError> {
        let locals: Locals = Locals::new(file);
        let constants: CodecConstants = CodecConstants::default();
        let java_fields: Vec<JvmField<'_>> =
            self.message_fields(file.context(), mod_path, message)?;
        let fields: Vec<(StoredField<'_>, ValueKind)> = java_fields
            .into_iter()
            .zip(message.fields())
            .map(|(field, schema_field): (JvmField<'_>, &MessageField)| {
                let hint: String = upper_snake_case(field.camel());
                let kind: ValueKind =
                    self.value_kind(file, &constants, hint.as_str(), field.type_tag);
                let stored: StoredField<'_> = StoredField {
                    field,
                    docs: Docs::of_member(schema_field),
                };
                (stored, kind)
            })
            .collect();

        let name: &str = file.type_name();
        let mut class: Class = Class::from(name)
            .with_access(Access::Public)
            .with_modifier(Modifier::Final)
            .with_implements(file.rt("Packet"))
            .with_implements(format!("Comparable<{name}>"))
            .with_implements(self.form_name(file, type_dec, Form::View))
            .with_implements(format!("{}<{name}>", file.rt("MutableMessage")));
        class.add_field(self.gen_codec_field(
            file,
            format!(
                "{}.message({name}::decode, {}::validate, {name}::readJson)",
                file.rt("codec.Named"),
                self.form_name(file, type_dec, Form::Ref)
            ),
        ));
        for field in self.gen_codec_constants(&constants) {
            class.add_field(field);
        }
        class.add_field(
            self.gen_tag_numbers(
                fields
                    .iter()
                    .map(|(field, _): &(StoredField<'_>, ValueKind)| field),
            ),
        );
        for (field, _) in &fields {
            for java_field in self.gen_stored_fields(file, field) {
                class.add_field(java_field);
            }
        }
        let unknown_type: String = self.unknown_fields_type(file);
        class.add_field(
            Field::from((Self::UNKNOWN_FIELDS, unknown_type.as_str()))
                .with_access(Access::Private)
                .with_initializer(format!("{}.of()", file.util("List"))),
        );
        class.add_constructor(
            Constructor::from(name)
                .with_access(Access::Public)
                .with_comment(" Creates a message with every field absent."),
        );
        for (field, _) in &fields {
            for function in self.gen_field_functions(file, field, "message") {
                class.add_function(function);
            }
            for function in self.gen_element_setters(file, field, None) {
                class.add_function(function);
            }
        }
        class.add_function(self.gen_unknown_fields(file));
        class.add_function(self.gen_drop_field(file, &fields));
        class.add_function(self.gen_drop_unknown_fields(
            format!("this.{} = {}.of()", Self::UNKNOWN_FIELDS, file.util("List")),
            false,
        ));
        class.add_function(self.gen_message_encode(file, &locals, &fields));
        class.add_function(self.gen_decode_all(file, &locals));
        class.add_function(self.gen_message_decode(file, &locals, &fields));
        class.add_function(
            self.gen_fields_write_json(
                file,
                &locals,
                fields
                    .iter()
                    .map(|(field, kind): &(StoredField<'_>, ValueKind)| (field, kind)),
                Some(format!(
                    "{}.writeUnknownJson(this.{}, {})",
                    file.rt("codec.Messages"),
                    Self::UNKNOWN_FIELDS,
                    locals.writer
                )),
            ),
        );
        class.add_function(self.gen_from_json(file, &locals));
        class.add_function(self.gen_message_read_json(file, &locals, &fields));
        class.add_function(self.gen_message_compare(file, &locals, &fields));
        let unknown: String = format!("this.{}", Self::UNKNOWN_FIELDS);
        class.add_function(self.gen_equals(
            file,
            &locals,
            &fields,
            &[format!(
                "{unknown}.equals({}.{})",
                locals.that,
                Self::UNKNOWN_FIELDS
            )],
        ));
        class.add_function(self.gen_hash_code(
            &locals,
            &fields,
            &[format!("{unknown}.hashCode()")],
        ));
        class.add_function(self.gen_to_string(
            file,
            &locals,
            &fields,
            &[(Self::UNKNOWN_FIELDS.to_string(), unknown)],
        ));
        self.add_type_docs(file, &mut class, type_dec, &[]);
        Ok(class)
    }

    /// Gets the type of the unknown fields.
    pub(crate) fn unknown_fields_type(&self, file: &JvmFile<'_>) -> String {
        format!("{}<{}>", file.util("List"), file.rt("types.UnknownField"))
    }

    /// Generates the getter of the unknown fields.
    fn gen_unknown_fields(&self, file: &JvmFile<'_>) -> Function {
        let mut function: Function =
            self.gen_public_function(Self::UNKNOWN_FIELDS, self.unknown_fields_type(file));
        function.add_comment(" Gets the fields the message doesn't know, which it writes back.");
        function.add_comment("");
        function.add_comment(" @return the immutable fields, in the order of their tag numbers");
        function.with_semi(format!("return this.{}", Self::UNKNOWN_FIELDS))
    }

    /// Gets the signature of the `compareTo` function of a message or a variant.
    pub(crate) fn gen_compare_signature(&self, file: &JvmFile<'_>, locals: &Locals) -> Function {
        Function::from(
            Signature::from("compareTo")
                .with_result("int")
                .with_param(Var::from((locals.other.as_str(), file.type_name()))),
        )
        .with_access(Access::Public)
        .with_annotation("Override")
    }

    /// Generates the `compareTo` function of a message, which compares it field by field.
    ///
    /// # Note
    /// - A message is ordered by its bytes, as Rust orders it, but the messages aren't written.
    /// - The headers are compared first, from the presence and the lengths of the fields.
    /// - With the same header, the values are compared in the order of their tag numbers.
    fn gen_message_compare(
        &self,
        file: &JvmFile<'_>,
        locals: &Locals,
        fields: &[(StoredField, ValueKind)],
    ) -> Function {
        let other: &str = locals.other.as_str();
        let order: &str = locals.order.as_str();
        let messages: String = file.rt("codec.Messages");
        let unknown = |owner: &str| -> String { format!("{owner}.{}", Self::UNKNOWN_FIELDS) };
        let mut sorted: Vec<&(StoredField, ValueKind)> = fields.iter().collect();
        sorted.sort_by_key(|(field, _): &&(StoredField, ValueKind)| field.field.tag_number);
        let lengths = |owner: &str| -> String {
            let lengths: Vec<String> = sorted
                .iter()
                .map(|(field, kind): &&(StoredField, ValueKind)| {
                    let stored: String = field.stored(owner);
                    let length: String =
                        self.encoded_length(file, kind, field.field.type_tag, stored.as_str());
                    format!("{} ? {length} : -1", field.is_present(owner))
                })
                .collect();
            format!("new int[] {{{}}}", lengths.join(", "))
        };
        let return_order = || -> IfStatement {
            IfStatement::from(format!("{order} != 0"))
                .with_success_statements(Block::default().with_semi(format!("return {order}")))
        };
        let unknown_values = |from: u32, to: u32| -> String {
            format!(
                "{messages}.compareUnknownValues({}, {}, {from}, {to})",
                unknown("this"),
                unknown(other)
            )
        };
        let mut function: Function = self
            .gen_compare_signature(file, locals)
            .with_semi(format!(
                "int {order} = {messages}.compareHeaders(TAG_NUMBERS, {}, {}, {}, {})",
                lengths("this"),
                unknown("this"),
                lengths(other),
                unknown(other)
            ))
            .with_statement(return_order());
        let mut previous: u32 = 0;
        for (field, kind) in sorted {
            let tag_number: u32 = u32::from(field.field.tag_number.expect("a message field"));
            if tag_number > previous + 1 {
                function.add_semi(format!(
                    "{order} = {}",
                    unknown_values(previous, tag_number)
                ));
                function.add_statement(return_order());
            }
            let (a, b): (String, String) = (field.stored("this"), field.stored(other));
            let compare: String =
                self.compare_encoded(file, kind, field.field.type_tag, a.as_str(), b.as_str());
            function.add_statement(
                IfStatement::from(field.is_present("this")).with_success_statements(
                    Block::default()
                        .with_semi(format!("{order} = {compare}"))
                        .with_statement(return_order()),
                ),
            );
            previous = tag_number;
        }
        function.with_semi(format!("return {}", unknown_values(previous, 65536)))
    }
}

impl JavaGenerator {
    //! Message: Dropping Fields

    /// The doc comment of a function of a buf that drops fields.
    const BUF_DROP_COMMENT: &str = " <p>A ref got before keeps the old bytes.";

    /// Creates the function of a message or its buf that drops a field by its tag number.
    pub(crate) fn gen_drop_field_signature(&self, file: &JvmFile<'_>, is_buf: bool) -> Function {
        let tag_number: String = file.local("tagNumber");
        let mut function: Function = Function::from(
            Signature::from(Self::DROP_FIELD)
                .with_result("boolean")
                .with_param(Var::from((tag_number.as_str(), "int"))),
        )
        .with_access(Access::Public)
        .with_annotation("Override")
        .with_comment(" Drops the field with the tag number, known or not.")
        .with_comment("");
        if is_buf {
            function.add_comment(Self::BUF_DROP_COMMENT);
            function.add_comment("");
        }
        function
            .with_comment(format!(" @param {tag_number} the tag number"))
            .with_comment(" @return whether the message had it")
    }

    /// Generates the function of a message that drops a field by its tag number.
    fn gen_drop_field(&self, file: &JvmFile<'_>, fields: &[(StoredField, ValueKind)]) -> Function {
        let tag_number: String = file.local("tagNumber");
        let drop_unknown: String = format!(
            "this.{0} = {1}.dropUnknownField(this.{0}, {tag_number})",
            Self::UNKNOWN_FIELDS,
            file.rt("codec.Messages")
        );
        let mut function: Function = self.gen_drop_field_signature(file, false).with_statement(
            IfStatement::from(format!("this.{}({tag_number}) == null", Self::GET_FIELD))
                .with_success_statements(Block::default().with_semi("return false")),
        );
        if fields.is_empty() {
            function.add_semi(drop_unknown);
        } else {
            let mut switch: SwitchStatement = SwitchStatement::from(tag_number.as_str());
            for (field, _) in fields {
                let tag_number: u16 = field.field.tag_number.expect("a message field");
                switch.add_switch_case(
                    SwitchCase::from(tag_number.to_string())
                        .with_expression(format!("this.{}()", field.field.function("clear"))),
                );
            }
            switch.add_switch_case(SwitchCase::default().with_expression(drop_unknown));
            function.add_statement(switch);
        }
        function.with_semi("return true")
    }

    /// Generates the function of a message or its buf that drops the unknown fields.
    ///
    /// # Note
    /// - The `drop` statement drops them.
    pub(crate) fn gen_drop_unknown_fields(&self, drop: String, is_buf: bool) -> Function {
        let mut function: Function = Function::from(Signature::from(Self::DROP_UNKNOWN_FIELDS))
            .with_access(Access::Public)
            .with_annotation("Override")
            .with_comment(" Drops the fields the message doesn't know.");
        if is_buf {
            function.add_comment("");
            function.add_comment(Self::BUF_DROP_COMMENT);
        }
        function.with_semi(drop)
    }
}

impl JavaGenerator {
    //! Message: Encoding

    /// Generates the `encodeTo` function of a message.
    ///
    /// # Note
    /// - The known fields and the unknown fields are written in the order of their tag numbers.
    pub(crate) fn gen_message_encode(
        &self,
        file: &JvmFile<'_>,
        locals: &Locals,
        fields: &[(StoredField, ValueKind)],
    ) -> Function {
        let writer: &str = locals.writer.as_str();
        let messages: String = file.rt("codec.Messages");
        let unknown: String = format!("this.{}", Self::UNKNOWN_FIELDS);
        let bits: String = file.local("bits");
        let high: String = file.local("high");
        let count: String = file.local("count");
        let ends: String = file.local("ends");
        let index: String = file.local("index");
        let mut sorted: Vec<&(StoredField, ValueKind)> = fields.iter().collect();
        sorted.sort_by_key(|(field, _): &&(StoredField, ValueKind)| field.field.tag_number);
        let tag = |field: &StoredField| -> u16 { field.field.tag_number.expect("a message field") };

        let mut function: Function = self
            .gen_encode_signature(file, locals)
            .with_semi(format!("{writer}.enter()"))
            .with_semi(format!("long {bits} = {messages}.unknownBits({unknown})"))
            .with_semi(format!(
                "int {high} = {messages}.unknownHighCount({unknown})"
            ));
        for (field, _) in &sorted {
            let tag_number: u16 = tag(field);
            let add: String = if tag_number <= BITS_TAG_NUMBERS {
                format!("{bits} |= 1L << {}", tag_number - 1)
            } else {
                format!("{high}++")
            };
            function.add_statement(
                IfStatement::from(field.is_present("this"))
                    .with_success_statements(Block::default().with_semi(add)),
            );
        }
        function.add_semi(format!("int {count} = Long.bitCount({bits}) + {high}"));

        let mut body: Block = Block::default()
            .with_semi(format!("{writer}.writeShort({high})"))
            .with_semi(format!("{writer}.writeLong({bits})"));
        let mut previous: u32 = u32::from(BITS_TAG_NUMBERS);
        for (field, _) in &sorted {
            let tag_number: u16 = tag(field);
            if tag_number <= BITS_TAG_NUMBERS {
                continue;
            }
            if u32::from(tag_number) > previous + 1 {
                body.add_semi(format!(
                    "{messages}.writeUnknownTags({writer}, {unknown}, {previous}, {tag_number})"
                ));
            }
            body.add_statement(
                IfStatement::from(field.is_present("this")).with_success_statements(
                    Block::default().with_semi(format!("{writer}.writeShort({tag_number})")),
                ),
            );
            previous = u32::from(tag_number);
        }
        body.add_semi(format!(
            "{messages}.writeUnknownTags({writer}, {unknown}, {previous}, 65536)"
        ));
        body.add_semi(format!("int {ends} = {writer}.reserve(4 * ({count} - 1))"));
        body.add_semi(format!("int {index} = 0"));
        let mut previous: u32 = 0;
        for (field, kind) in &sorted {
            let tag_number: u16 = tag(field);
            if u32::from(tag_number) > previous + 1 {
                body.add_semi(format!(
                    "{index} = {messages}.writeUnknownFields({writer}, {unknown}, {previous}, \
                     {tag_number}, {ends}, {index})"
                ));
            }
            let stored: String = field.stored("this");
            body.add_statement(
                IfStatement::from(field.is_present("this")).with_success_statements(
                    Block::default()
                        .with_semi(format!(
                            "{index} = {messages}.startField({writer}, {ends}, {index})"
                        ))
                        .with_semi(self.encode_value(kind, stored.as_str(), writer)),
                ),
            );
            previous = u32::from(tag_number);
        }
        body.add_semi(format!(
            "{messages}.writeUnknownFields({writer}, {unknown}, {previous}, 65536, {ends}, {index})"
        ));
        function
            .add_statement(IfStatement::from(format!("{count} > 0")).with_success_statements(body));
        function.with_semi(format!("{writer}.exit()"))
    }
}

impl JavaGenerator {
    //! Message: Decoding

    /// Gets the statements that set the `field` of the `owner` to the bytes of the `slice`.
    fn decode_field_statements(
        &self,
        file: &JvmFile<'_>,
        field: &StoredField,
        kind: &ValueKind,
        owner: &str,
        slice: [&str; 4],
    ) -> Block {
        let [bytes, start, end, levels]: [&str; 4] = slice;
        let mut block: Block = Block::default();
        if let Some(size) = self.checked_size(kind) {
            block.add_semi(format!(
                "{}.checkSize({start}, {end}, {size})",
                file.rt("codec.Read")
            ));
        }
        let decode: String = self.decode_value(file, kind, bytes, start, end, levels);
        block.add_semi(format!("{} = {decode}", field.stored(owner)));
        if field.has_flag() {
            block.add_semi(format!("{owner}.{} = true", field.field.has()));
        }
        block
    }

    /// Generates the static `decode` function of a message.
    fn gen_message_decode(
        &self,
        file: &JvmFile<'_>,
        locals: &Locals,
        fields: &[(StoredField, ValueKind)],
    ) -> Function {
        let bytes: &str = locals.bytes.as_str();
        let value: &str = locals.value.as_str();
        let reader: String = file.local("fields");
        let unknown: String = file.local(Self::UNKNOWN_FIELDS);
        let message_reader: String = file.rt("codec.MessageReader");
        let messages: String = file.rt("codec.Messages");
        let start: String = format!("{reader}.start()");
        let end: String = format!("{reader}.end()");
        let tag_number: String = format!("{reader}.tagNumber()");
        let below: String = locals.below();
        let add_unknown: String = format!(
            "{unknown} = {messages}.addUnknownField({unknown}, {tag_number}, {bytes}, {start}, \
             {end})"
        );

        let mut loop_: WhileLoop = WhileLoop::from(format!("{reader}.next()"));
        if fields.is_empty() {
            loop_.add_semi(add_unknown);
        } else {
            let mut switch: SwitchStatement = SwitchStatement::from(tag_number.as_str());
            for (field, kind) in fields {
                let mut case: SwitchCase =
                    SwitchCase::from(field.field.tag_number.expect("a message field").to_string());
                let block: Block = self.decode_field_statements(
                    file,
                    field,
                    kind,
                    value,
                    [bytes, start.as_str(), end.as_str(), below.as_str()],
                );
                for statement in Vec::from(block) {
                    case.add_boxed_statement(statement);
                }
                switch.add_switch_case(case);
            }
            switch.add_switch_case(SwitchCase::default().with_semi(add_unknown));
            loop_.add_statement(switch);
        }
        self.gen_decode_signature(file, locals)
            .with_semi(format!(
                "{}.checkLevels({})",
                file.rt("codec.Read"),
                locals.levels
            ))
            .with_semi(format!(
                "{message_reader} {reader} = new {message_reader}({bytes}, {}, {})",
                locals.start, locals.end
            ))
            .with_semi(format!("{0} {value} = new {0}()", file.type_name()))
            .with_semi(format!(
                "{} {unknown} = null",
                self.unknown_fields_type(file)
            ))
            .with_statement(loop_)
            .with_semi(format!(
                "{value}.{} = {messages}.freeze({unknown})",
                Self::UNKNOWN_FIELDS
            ))
            .with_semi(format!("return {value}"))
    }
}

impl JavaGenerator {
    //! Message: JSON

    /// Gets the codec of a value of the `kind`.
    pub(crate) fn kind_codec(
        &self,
        file: &JvmFile<'_>,
        kind: &ValueKind,
        type_tag: &proto_packet_tree::TypeTag,
    ) -> String {
        match kind {
            ValueKind::Codec(codec) => codec.clone(),
            _ => self.codec(file, type_tag),
        }
    }

    /// Generates the static `readJson` function of a message.
    ///
    /// # Note
    /// - A field is read by its name, or by its tag number and the base-64 of its bytes.
    fn gen_message_read_json(
        &self,
        file: &JvmFile<'_>,
        locals: &Locals,
        fields: &[(StoredField, ValueKind)],
    ) -> Function {
        let reader: &str = locals.reader.as_str();
        let value: &str = locals.value.as_str();
        let name: &str = locals.name.as_str();
        let json: String = file.rt("codec.Json");
        let unknown: String = file.local(Self::UNKNOWN_FIELDS);
        let messages: String = file.rt("codec.Messages");

        let seen = |index: usize| -> String { file.local(format!("seen{}", index / 64).as_str()) };
        let mut switch: SwitchStatement = SwitchStatement::from(name);
        for (index, (field, kind)) in fields.iter().enumerate() {
            let mask: String = seen(index);
            switch.add_switch_case(self.gen_optional_json_case(
                file,
                locals,
                field,
                kind,
                mask.as_str(),
                index % 64,
            ));
        }
        for (index, (field, kind)) in fields.iter().enumerate() {
            let mask: String = seen(index);
            let codec: String = self.kind_codec(file, kind, field.field.type_tag);
            let decoded: String = format!("{json}.decodeBytes({reader}, {codec})");
            let decoded: String = match field.primitive() {
                Some(primitive) => primitive.to_stored(file, decoded.as_str()),
                None => decoded,
            };
            let mut case: SwitchCase = SwitchCase::from(format!(
                "\"{}\"",
                field.field.tag_number.expect("a message field")
            ))
            .with_semi(format!(
                "{mask} = {json}.seen({reader}, {name}, {mask}, 1L << {})",
                index % 64
            ))
            .with_semi(format!("{} = {decoded}", field.stored(value)));
            if field.has_flag() {
                case.add_semi(format!("{value}.{} = true", field.field.has()));
            }
            switch.add_switch_case(case);
        }
        switch.add_switch_case(SwitchCase::default().with_semi(format!(
            "{unknown} = {messages}.readUnknownJson({unknown}, {name}, {reader})"
        )));
        let mut loop_: WhileLoop = WhileLoop::from(format!("{reader}.hasNext()"));
        loop_.add_semi(format!("String {name} = {reader}.nextName()"));
        loop_.add_statement(switch);
        let mut function: Function = self
            .gen_read_json_signature(file, locals)
            .with_semi(format!("{reader}.enter()"))
            .with_semi(format!("{reader}.beginObject()"))
            .with_semi(format!("{0} {value} = new {0}()", file.type_name()))
            .with_semi(format!(
                "{} {unknown} = null",
                self.unknown_fields_type(file)
            ));
        for mask in 0..fields.len().div_ceil(64) {
            function.add_semi(format!("long {} = 0", seen(mask * 64)));
        }
        function
            .with_statement(loop_)
            .with_semi(format!("{reader}.endObject()"))
            .with_semi(format!(
                "{value}.{} = {messages}.freezeJson({unknown}, {reader})",
                Self::UNKNOWN_FIELDS
            ))
            .with_semi(format!("{reader}.exit()"))
            .with_semi(format!("return {value}"))
    }
}
