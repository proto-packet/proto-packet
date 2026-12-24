use crate::jvm::{CodecConstants, Form, JvmField, JvmFile, JvmNames, JvmTypes};
use crate::kotlin::{KotlinGenerator, Locals, StoredField, UnknownFields};
use crate::{Docs, GenError};
use code_gen::kotlin::{
    Access, Class, Function, IfStatement, Object, Property, Signature, Var, VarInit, WhenCase,
    WhenStatement, WhileLoop, WithAccess, WithComments, WithCompanion, WithExpression,
    WithFunctions, WithProperties, WithResult, WithSupertypes, WithVarParams,
};
use code_gen::{Block, WithStatements};
use proto_packet_tree::{Message, MessageField, ModPath, TypeDec};

/// The largest tag number with a bit in the tag bits of a message.
const BITS_TAG_NUMBERS: u16 = 64;

/// The name of the constant of the tag numbers of the fields of a message.
const TAG_NUMBERS: &str = "TAG_NUMBERS";

impl KotlinGenerator {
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
        let kotlin_fields: Vec<JvmField<'_>> =
            self.message_fields(file.context(), mod_path, message)?;
        let fields: Vec<StoredField<'_>> = kotlin_fields
            .into_iter()
            .zip(message.fields())
            .map(|(field, schema_field): (JvmField<'_>, &MessageField)| {
                let hint: String = self.field_hint(field.name.as_str());
                StoredField {
                    kind: self.value_kind(file, &constants, hint.as_str(), field.type_tag),
                    field,
                    docs: Docs::of_member(schema_field),
                }
            })
            .collect();
        let unknown: UnknownFields = UnknownFields {
            tag_numbers: TAG_NUMBERS.to_string(),
        };

        let name: &str = file.type_name();
        let this_unknown: String = format!("this.{}", Self::UNKNOWN_FIELDS);
        let mut class: Class = self
            .gen_fields_class(file, &constants, &fields, Some(&unknown), "message")
            .with_supertype(file.rt("Packet"))
            .with_supertype(format!("{}<{name}>", file.kt("Comparable")))
            .with_supertype(self.form_name(file, type_dec, Form::View));
        class.add_function(self.gen_drop_field(file, &locals, &fields));
        class.add_function(self.gen_drop_unknown_fields(file, &fields));
        class.add_function(self.gen_message_encode(file, &locals, &fields));
        class.add_function(self.gen_fields_write_json(
            file,
            &locals,
            &fields,
            Some(format!(
                "{}.writeUnknownJson({this_unknown}, {})",
                file.rt("codec.Messages"),
                locals.writer
            )),
        ));
        class.add_function(self.gen_compare_encoded(file, &locals));
        let mut checks: Vec<String> = self.field_equal_checks(file, &locals, &fields);
        checks.push(format!(
            "{this_unknown} == {}.{}",
            locals.other,
            Self::UNKNOWN_FIELDS
        ));
        class.add_function(self.gen_equals(file, &locals, name, checks));
        let mut hashes: Vec<String> = self.field_hashes(&fields);
        hashes.push(format!("{this_unknown}.hashCode()"));
        class.add_function(self.gen_hash_code(file, &locals, hashes));
        let mut parts: Vec<(String, Block)> = self.field_text_parts(file, &locals, &fields);
        parts.push((
            Self::UNKNOWN_FIELDS.to_string(),
            Block::default().with_literal(format!("{}.append({this_unknown})", locals.text)),
        ));
        class.add_function(self.gen_to_string(file, &locals, name, parts));

        let mut companion: Object = Object::default().with_property(self.gen_codec_property(
            file,
            file.rt("codec.Codec").as_str(),
            format!(
                "{}.message(::decode, {}, ::readJson)",
                file.rt("codec.Named"),
                self.validator(file, type_dec)
            ),
        ));
        let decode_all: Function = self.gen_decode_all(file, &locals);
        let decode: Function = self.gen_message_decode(file, &locals, &fields);
        let from_json: Function = self.gen_from_json(file, &locals);
        let read_json: Function = self.gen_message_read_json(file, &locals, &fields);
        let mut tag_numbers: Vec<u16> = fields
            .iter()
            .map(|field: &StoredField| self.tag_number(field))
            .collect();
        tag_numbers.sort_unstable();
        let tag_numbers: Vec<String> = tag_numbers.iter().map(u16::to_string).collect();
        companion.add_property(
            Property::from(Var::from((TAG_NUMBERS, file.kt("IntArray"))))
                .with_access(Access::Private)
                .with_initializer(format!("intArrayOf({})", tag_numbers.join(", "))),
        );
        for property in self.gen_codec_constants(&constants) {
            companion.add_property(property);
        }
        companion.add_function(decode_all);
        companion.add_function(decode);
        companion.add_function(from_json);
        companion.add_function(read_json);
        class.set_companion(companion);

        let has_deprecated: bool = fields
            .iter()
            .any(|field: &StoredField| field.docs.is_deprecated());
        self.add_type_docs(file, &mut class, type_dec, has_deprecated);
        Ok(class)
    }

    /// Gets the tag number of the message `field`.
    fn tag_number(&self, field: &StoredField) -> u16 {
        field
            .field
            .tag_number
            .expect("a message field has a tag number")
    }

    /// Generates the function that creates a copy of the message without the field of a tag number.
    fn gen_drop_field(
        &self,
        file: &JvmFile<'_>,
        locals: &Locals,
        fields: &[StoredField],
    ) -> Function {
        let tag_number: &str = locals.tag_number.as_str();
        let drop_unknown: String = format!(
            "this.copy({0} = {1}.dropUnknownField(this.{0}, {tag_number}))",
            Self::UNKNOWN_FIELDS,
            file.rt("codec.Messages")
        );
        let function: Function = Function::from(
            Signature::from(Self::DROP_FIELD)
                .with_param(Var::from((tag_number, file.kt("Int"))))
                .with_result(file.type_name()),
        )
        .with_comment(format!(
            " Creates a copy of the message without the field with the `{tag_number}`, known or \
             not."
        ))
        .with_comment("")
        .with_comment(" A message that doesn't have the field is returned as it is.")
        .with_statement(
            IfStatement::from(format!("this.{}({tag_number}) == null", Self::GET_FIELD))
                .with_success_statements(Block::default().with_literal("return this")),
        );
        if fields.is_empty() {
            return function.with_literal(format!("return {drop_unknown}"));
        }
        let mut when: WhenStatement = WhenStatement::from(tag_number).with_return();
        for field in fields {
            when.add_when_case(
                WhenCase::from(self.tag_number(field).to_string())
                    .with_expression(format!("this.copy({} = null)", field.name())),
            );
        }
        when.add_when_case(WhenCase::from("else").with_expression(drop_unknown));
        function.with_statement(when)
    }

    /// Generates the function that creates a copy of the message without its unknown fields.
    fn gen_drop_unknown_fields(&self, file: &JvmFile<'_>, fields: &[StoredField]) -> Function {
        let mut values: Vec<String> = fields
            .iter()
            .map(|field: &StoredField| field.stored("this"))
            .collect();
        values.push("emptyList()".to_string());
        Function::from(Signature::from(Self::DROP_UNKNOWN_FIELDS).with_result(file.type_name()))
            .with_comment(" Creates a copy of the message without the fields it doesn't know.")
            .with_expression(format!(
                "{}({})",
                file.type_name(),
                self.constructor_args(file, values, true)
            ))
    }
}

impl KotlinGenerator {
    //! Message: Encoding

    /// Generates the `encodeTo` function of a message.
    ///
    /// # Note
    /// - The known fields and the unknown fields are written in the order of their tag numbers.
    pub(crate) fn gen_message_encode(
        &self,
        file: &JvmFile<'_>,
        locals: &Locals,
        fields: &[StoredField],
    ) -> Function {
        let writer: &str = locals.writer.as_str();
        let messages: String = file.rt("codec.Messages");
        let unknown: String = format!("this.{}", Self::UNKNOWN_FIELDS);
        let int: String = file.kt("Int");
        let bits: String = file.local("bits");
        let high: String = file.local("high");
        let count: String = file.local("count");
        let ends: &str = locals.ends.as_str();
        let index: String = file.local("index");
        let mut sorted: Vec<&StoredField> = fields.iter().collect();
        sorted.sort_by_key(|field: &&StoredField| self.tag_number(field));

        let has_low: bool = sorted
            .iter()
            .any(|field: &&StoredField| self.tag_number(field) <= BITS_TAG_NUMBERS);
        let has_high: bool = sorted
            .iter()
            .any(|field: &&StoredField| self.tag_number(field) > BITS_TAG_NUMBERS);
        let mut function: Function = self
            .gen_encode_signature(file, locals)
            .with_literal(format!("{writer}.enter()"))
            .with_statement(self.local_init(
                bits.as_str(),
                file.kt("Long").as_str(),
                format!("{messages}.unknownBits({unknown})"),
                has_low,
            ))
            .with_statement(self.local_init(
                high.as_str(),
                int.as_str(),
                format!("{messages}.unknownHighCount({unknown})"),
                has_high,
            ));
        for field in &sorted {
            let tag_number: u16 = self.tag_number(field);
            let add: String = if tag_number <= BITS_TAG_NUMBERS {
                format!("{bits} = {bits} or (1L shl {})", tag_number - 1)
            } else {
                format!("{high}++")
            };
            function.add_statement(
                IfStatement::from(field.is_present("this"))
                    .with_success_statements(Block::default().with_literal(add)),
            );
        }
        function.add_statement(VarInit::from((
            Var::from((count.as_str(), int.as_str())),
            format!("{bits}.countOneBits() + {high}"),
        )));

        let mut body: Block = Block::default()
            .with_literal(format!("{writer}.writeShort({high})"))
            .with_literal(format!("{writer}.writeLong({bits})"));
        let mut previous: u32 = u32::from(BITS_TAG_NUMBERS);
        for field in &sorted {
            let tag_number: u16 = self.tag_number(field);
            if tag_number <= BITS_TAG_NUMBERS {
                continue;
            }
            if u32::from(tag_number) > previous + 1 {
                body.add_literal(format!(
                    "{messages}.writeUnknownTags({writer}, {unknown}, {previous}, {tag_number})"
                ));
            }
            body.add_statement(
                IfStatement::from(field.is_present("this")).with_success_statements(
                    Block::default().with_literal(format!("{writer}.writeShort({tag_number})")),
                ),
            );
            previous = u32::from(tag_number);
        }
        body.add_literal(format!(
            "{messages}.writeUnknownTags({writer}, {unknown}, {previous}, 65536)"
        ));
        body.add_statement(VarInit::from((
            Var::from((ends, int.as_str())),
            format!("{writer}.reserve(4 * ({count} - 1))"),
        )));
        body.add_statement(
            VarInit::from((Var::from((index.as_str(), int.as_str())), "0")).with_mutable(),
        );
        let mut previous: u32 = 0;
        for field in &sorted {
            let tag_number: u16 = self.tag_number(field);
            if u32::from(tag_number) > previous + 1 {
                body.add_literal(format!(
                    "{index} = {messages}.writeUnknownFields({writer}, {unknown}, {previous}, \
                     {tag_number}, {ends}, {index})"
                ));
            }
            let stored: String = field.stored("this");
            body.add_statement(
                IfStatement::from(field.is_present("this")).with_success_statements(
                    Block::default()
                        .with_literal(format!(
                            "{index} = {messages}.startField({writer}, {ends}, {index})"
                        ))
                        .with_literal(self.encode_value(&field.kind, stored.as_str(), writer)),
                ),
            );
            previous = u32::from(tag_number);
        }
        body.add_literal(format!(
            "{messages}.writeUnknownFields({writer}, {unknown}, {previous}, 65536, {ends}, {index})"
        ));
        function
            .add_statement(IfStatement::from(format!("{count} > 0")).with_success_statements(body));
        function.with_literal(format!("{writer}.exit()"))
    }
}

impl KotlinGenerator {
    //! Message: Decoding

    /// Generates the static `decode` function of a message.
    fn gen_message_decode(
        &self,
        file: &JvmFile<'_>,
        locals: &Locals,
        fields: &[StoredField],
    ) -> Function {
        let bytes: &str = locals.bytes.as_str();
        let reader: &str = locals.fields.as_str();
        let unknown: &str = locals.unknown.as_str();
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

        let mut function: Function = self
            .gen_decode_signature(file, locals)
            .with_literal(format!(
                "{}.checkLevels({})",
                file.rt("codec.Read"),
                locals.levels
            ))
            .with_statement(VarInit::from((
                Var::from((reader, message_reader.as_str())),
                format!(
                    "{message_reader}({bytes}, {}, {})",
                    locals.start, locals.end
                ),
            )));
        let mut loop_: WhileLoop = WhileLoop::from(format!("{reader}.next()"));
        let mut when: WhenStatement = WhenStatement::from(tag_number.as_str());
        let mut values: Vec<String> = Vec::default();
        for field in fields {
            let local: String =
                locals.field_local(self, field.name(), &locals.message_decode_locals());
            function.add_statement(self.nullable_local(file, field, local.as_str()));
            let mut case: WhenCase = WhenCase::from(self.tag_number(field).to_string());
            if let Some(size) = self.checked_size(&field.kind) {
                case.add_literal(format!(
                    "{}.checkSize({start}, {end}, {size})",
                    file.rt("codec.Read")
                ));
            }
            let decode: String = self.decode_value(
                file,
                &field.kind,
                [bytes, start.as_str(), end.as_str(), below.as_str()],
            );
            case.add_literal(format!("{local} = {decode}"));
            when.add_when_case(case);
            values.push(local);
        }
        when.add_when_case(WhenCase::from("else").with_expression(add_unknown));
        loop_.add_statement(when);
        function.add_statement(
            VarInit::from((
                Var::from((unknown, format!("{}?", self.unknown_fields_type(file)))),
                "null",
            ))
            .with_mutable(),
        );
        values.push(format!("{messages}.freeze({unknown})"));
        function.with_statement(loop_).with_literal(format!(
            "return {}({})",
            file.type_name(),
            self.constructor_args(file, values, true)
        ))
    }

    /// Creates the mutable local of the value of the `field`, which starts as `null`.
    fn nullable_local(&self, file: &JvmFile<'_>, field: &StoredField, local: &str) -> VarInit {
        let kotlin_type: String = format!("{}?", self.ref_type(file, field.type_tag()));
        VarInit::from((Var::from((local, kotlin_type)), "null")).with_mutable()
    }
}

impl KotlinGenerator {
    //! Message: JSON

    /// Generates the static `readJson` function of a message.
    ///
    /// # Note
    /// - A field is read by its name, or by its tag number and the base-64 of its bytes.
    fn gen_message_read_json(
        &self,
        file: &JvmFile<'_>,
        locals: &Locals,
        fields: &[StoredField],
    ) -> Function {
        let reader: &str = locals.reader.as_str();
        let name: &str = locals.name.as_str();
        let json: String = file.rt("codec.Json");
        let unknown: &str = locals.unknown.as_str();
        let messages: String = file.rt("codec.Messages");

        let seen_names: Vec<String> = (0..fields.len().div_ceil(64))
            .map(|mask: usize| file.local(format!("seen{mask}").as_str()))
            .collect();
        let mut taken: Vec<&String> = locals.read_json_locals().to_vec();
        taken.extend(seen_names.iter());

        let mut function: Function = self
            .gen_read_json_signature(file, locals)
            .with_literal(format!("{reader}.enter()"))
            .with_literal(format!("{reader}.beginObject()"));
        for seen_name in &seen_names {
            function.add_statement(
                VarInit::from((Var::from((seen_name.as_str(), file.kt("Long"))), "0L"))
                    .with_mutable(),
            );
        }
        let mut when: WhenStatement = WhenStatement::from(name);
        let mut values: Vec<String> = Vec::default();
        for (index, field) in fields.iter().enumerate() {
            let local: String = locals.field_local(self, field.name(), &taken);
            function.add_statement(self.nullable_local(file, field, local.as_str()));
            when.add_when_case(self.gen_field_json_case(
                file,
                locals,
                field,
                local.as_str(),
                seen_names[index / 64].as_str(),
                index % 64,
            ));
            values.push(local);
        }
        for (index, (field, local)) in fields.iter().zip(&values).enumerate() {
            let mask: &str = seen_names[index / 64].as_str();
            let codec: String = self.kind_codec(file, &field.kind, field.type_tag());
            let case: WhenCase = WhenCase::from(format!("\"{}\"", self.tag_number(field)))
                .with_literal(format!(
                    "{mask} = {json}.seen({reader}, {name}, {mask}, 1L shl {})",
                    index % 64
                ))
                .with_literal(format!("{local} = {json}.decodeBytes({reader}, {codec})"));
            when.add_when_case(case);
        }
        when.add_when_case(WhenCase::from("else").with_expression(format!(
            "{unknown} = {messages}.readUnknownJson({unknown}, {name}, {reader})"
        )));
        function.add_statement(
            VarInit::from((
                Var::from((unknown, format!("{}?", self.unknown_fields_type(file)))),
                "null",
            ))
            .with_mutable(),
        );
        let mut loop_: WhileLoop = WhileLoop::from(format!("{reader}.hasNext()"));
        loop_.add_statement(VarInit::from((
            Var::from((name, file.kt("String"))),
            format!("{reader}.nextName()"),
        )));
        loop_.add_statement(when);
        values.push(format!("{messages}.freezeJson({unknown}, {reader})"));
        function
            .with_statement(loop_)
            .with_literal(format!("{reader}.endObject()"))
            .with_literal(format!("{reader}.exit()"))
            .with_literal(format!(
                "return {}({})",
                file.type_name(),
                self.constructor_args(file, values, true)
            ))
    }
}
