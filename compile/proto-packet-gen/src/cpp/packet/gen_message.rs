use crate::cpp::{
    Check, CodecLevels, CppGenerator, FormsCode, FunctionDef, Indented, LambdaCall, ProjectContext,
    Specialization, TypeCode,
};
use code_gen::cpp::{Access, Class, Field, SwitchCase, SwitchStatement, WithAccess, WithComments};
use code_gen::{Block, Statement, WithStatements};
use proto_packet_tree::{
    Message, MessageField, QualifiedNameRef, TypeDec, WithFieldName, WithTypeTag,
};

/// A field of a message, with what its code needs.
pub(super) struct MessageMember<'a> {
    /// The C++ identifier.
    pub(super) ident: String,

    /// The name in the schema, which is its name in JSON.
    pub(super) name: &'a str,

    /// The tag number.
    pub(super) tag: u16,

    /// The codec of its value.
    pub(super) codec: String,

    /// The codec of its value, in the namespace of the type.
    pub(super) form_codec: String,

    /// The field.
    pub(super) field: &'a MessageField,
}

impl CppGenerator {
    //! Messages

    /// Generates the code of the `message` with the linked `name`.
    pub(crate) fn gen_message(
        &self,
        cx: &ProjectContext,
        name: QualifiedNameRef<'_>,
        type_dec: &TypeDec,
        message: &Message,
    ) -> TypeCode {
        let cpp_name: &str = cx.type_cpp_name(name);
        let cpp_type: String = self.qualified_name(cx, name);
        let mut members: Vec<MessageMember<'_>> = message
            .fields()
            .iter()
            .map(|field: &MessageField| MessageMember {
                ident: self.message_field_ident(field),
                name: field.field_name().value(),
                tag: field.tag_number().get(),
                codec: self.member_codec(cx, field.type_tag(), field.is_boxed()),
                form_codec: self.scoped_member_codec(
                    cx,
                    field.type_tag(),
                    field.is_boxed(),
                    Self::CODEC_SCOPE,
                ),
                field,
            })
            .collect();
        let mut native: Vec<Box<dyn Statement>> =
            vec![Box::new(self.message_class(cx, type_dec, message))];
        native.extend(self.operator_decs(cpp_name, true));
        let mut tags: Vec<u16> = members
            .iter()
            .map(|member: &MessageMember| member.tag)
            .collect();
        tags.sort_unstable();
        let codec: Specialization = Specialization::new(format!("Type<{cpp_type}>"))
            .with_comment(format!(" The codec of `{cpp_name}`."))
            .with_base("MessageTraits")
            .with_body(
                self.codec_body(cx, name, Some(&tags), false, true)
                    .with_statement(self.for_each_field_dec()),
            );
        let operators: Vec<Box<dyn Statement>> = vec![
            Box::new(self.equal_operator(cpp_name, self.message_equal(&members))),
            Box::new(self.compare_operator(cpp_name, self.compare_by_bytes(cpp_type.as_str()))),
        ];
        let levels: CodecLevels = self.codec_levels(cx, name);
        let json_write: Block = self.message_write_json(&members);
        let json_read: Block = self.message_read_json(&members, levels);
        let forms: FormsCode = self.message_forms(cx, name, &members);
        let for_each_field: Block = self.for_each_field_function(
            &cpp_type,
            members
                .iter()
                .map(|member: &MessageMember<'_>| (member.ident.as_str(), member.name, member.tag)),
        );
        members.sort_by_key(|member: &MessageMember<'_>| member.tag);
        let mut functions: Vec<Box<dyn Statement>> = vec![
            self.codec_function(
                &cpp_type,
                "measure",
                levels,
                self.message_measure(&members, false, levels),
            ),
            self.codec_function(
                &cpp_type,
                "write",
                levels,
                self.message_write(&members, false),
            ),
            self.codec_function(
                &cpp_type,
                "read",
                levels,
                self.message_read(&members, levels),
            ),
            self.codec_function(&cpp_type, "write_json", levels, json_write),
            self.codec_function(&cpp_type, "read_json", levels, json_read),
            self.validate_function(
                &cpp_type,
                "validate",
                levels,
                self.message_validate(&members, levels),
            ),
            self.compare_function(&cpp_type, self.message_compare(&members)),
            self.builder_function(
                &cpp_type,
                "measure",
                levels,
                self.message_measure(&members, true, levels),
            ),
            self.builder_function(
                &cpp_type,
                "write",
                levels,
                self.message_write(&members, true),
            ),
        ]
        .into_iter()
        .map(|function: FunctionDef| Box::new(function) as Box<dyn Statement>)
        .collect();
        functions.push(Box::new(for_each_field));
        TypeCode {
            native: self.spaced(native),
            codec,
            operators: self.spaced(operators),
            functions: self.spaced(functions),
            forms: self.spaced(forms.classes),
            form_functions: self.spaced(forms.definitions),
        }
    }

    /// Gets the C++ struct of the `message`.
    ///
    /// # Note
    /// - Each field is optional, and the struct keeps the fields it doesn't know.
    fn message_class(&self, cx: &ProjectContext, type_dec: &TypeDec, message: &Message) -> Class {
        let name: String = self.deprecated_name(Self::LANGUAGE.type_name(type_dec), type_dec);
        let mut class: Class = Class::from(name).with_struct(true);
        for comment in self.type_docs(type_dec) {
            class.add_comment(comment);
        }
        for field in message.fields() {
            let member_type: String = self.member_type(cx, field.type_tag(), field.is_boxed());
            let mut member: Field = Field::from((
                self.message_field_ident(field),
                self.deprecated_name(&format!("std::optional<{member_type}>"), field),
            ))
            .with_access(Access::Public);
            for comment in self.member_docs(field) {
                member.add_comment(comment);
            }
            class.add_field(member);
        }
        class.add_field(
            Field::from((Self::UNKNOWN_FIELDS, "proto_packet::UnknownFields"))
                .with_access(Access::Public)
                .with_comment(" The fields the type doesn't know, by their tag numbers."),
        );
        class
    }

    /// Gets the body of the `==` operator of a message with the `members`.
    fn message_equal(&self, members: &[MessageMember<'_>]) -> Block {
        let mut block: Block = Block::default();
        for (index, member) in members.iter().enumerate() {
            let ident: &str = member.ident.as_str();
            let start: &str = if index == 0 { "return " } else { "       " };
            block.add_literal(format!(
                "{start}proto_packet::equal(a.{ident}, b.{ident}) &&"
            ));
        }
        let start: &str = if members.is_empty() {
            "return "
        } else {
            "       "
        };
        let unknown: &str = Self::UNKNOWN_FIELDS;
        block.with_literal(format!("{start}a.{unknown} == b.{unknown};"))
    }
}

impl CppGenerator {
    //! Message Codec Functions

    /// Gets the body of the `measure` function of a message, or of its builder if `is_source`.
    ///
    /// # Note
    /// - The `members` are by tag.
    /// - A builder has no unknown fields, so a builder of no fields is no bytes.
    fn message_measure(
        &self,
        members: &[MessageMember<'_>],
        is_source: bool,
        levels: CodecLevels,
    ) -> Block {
        let mut block: Block = levels.enter();
        if is_source && members.is_empty() {
            return block.with_semi("return Error::None");
        }
        block.add_semi("MessageSize total");
        for member in members {
            let ident: &str = member.ident.as_str();
            let value: String = format!("*value.{ident}");
            block.add_literal(format!("if (value.{ident}) {{"));
            block.add_statement(Indented::new(
                Block::default()
                    .with_semi("std::size_t field_len = 0")
                    .with_statement(Check::new(self.measure_call(
                        &member.codec,
                        &value,
                        "field_len",
                        is_source,
                        levels,
                    )))
                    .with_statement(Check::new(format!("total.add({}, field_len)", member.tag))),
            ));
            block.add_literal("}");
        }
        if !is_source {
            block.add_statement(Check::new(format!(
                "total.add_unknown(value.{}, tags)",
                Self::UNKNOWN_FIELDS
            )));
        }
        block.with_semi("return total.finish(len)")
    }

    /// Gets the body of the `write` function of a message, or of its builder if `is_source`.
    ///
    /// # Note
    /// - The `members` are by tag.
    /// - Each field is counted, then the header is written, then the fields in tag order.
    fn message_write(&self, members: &[MessageMember<'_>], is_source: bool) -> Block {
        if is_source && members.is_empty() {
            return Block::default().with_semi("return out");
        }
        let unknown: String = if is_source {
            "no_unknown_fields()".to_string()
        } else {
            format!("value.{}", Self::UNKNOWN_FIELDS)
        };
        let mut block: Block =
            Block::default().with_semi(format!("MessageWriter writer(out, {unknown})"));
        for member in members {
            block.add_semi(format!(
                "writer.add({}, value.{}.has_value())",
                member.tag, member.ident
            ));
        }
        block.add_semi("writer.start()");
        for member in members {
            let ident: &str = member.ident.as_str();
            let out: String = format!("writer.begin({})", member.tag);
            block.add_literal(format!("if (value.{ident}) {{"));
            block.add_semi(format!(
                "    writer.end({})",
                self.write_call(&member.codec, &format!("*value.{ident}"), &out, is_source)
            ));
            block.add_literal("}");
        }
        block.with_semi("return writer.finish()")
    }

    /// Gets the body of the `validate` function of a message, with its `members` by tag.
    ///
    /// # Note
    /// - A field with a tag the message doesn't know can be any bytes.
    fn message_validate(&self, members: &[MessageMember<'_>], levels: CodecLevels) -> Block {
        let cases: Vec<(String, String)> = members
            .iter()
            .map(|member: &MessageMember<'_>| {
                (
                    member.tag.to_string(),
                    format!(
                        "return check_value<{}>(field{})",
                        member.codec,
                        levels.arg()
                    ),
                )
            })
            .collect();
        let body: Block = self.merged_switch("tag", cases, "return Error::None");
        levels.enter().with_statement(
            LambdaCall::new("return read_message(bytes, ", body)
                .with_param("std::uint16_t", "tag")
                .with_param("Bytes", "field"),
        )
    }

    /// Gets the body of the `compare` function of a message, with its `members` by tag.
    ///
    /// # Note
    /// - The messages are compared from the lengths and the values of their fields, as in Rust.
    /// - A field that can't be measured is in a message that is written to compare it.
    /// - Two messages that can't be written are compared by their fields.
    fn message_compare(&self, members: &[MessageMember<'_>]) -> Block {
        let unknown: &str = Self::UNKNOWN_FIELDS;
        let compare: Block = self.merged_switch(
            "index",
            members
                .iter()
                .enumerate()
                .map(|(index, member): (usize, &MessageMember<'_>)| {
                    (
                        index.to_string(),
                        format!(
                            "return compare_field<{}>(a.{1}, b.{1})",
                            member.codec, member.ident
                        ),
                    )
                })
                .collect(),
            "return std::strong_ordering::equal",
        );
        if members.is_empty() {
            return Block::default()
                .with_statement(
                    LambdaCall::new(
                        format!(
                            "const std::optional<std::strong_ordering> order = \
                             compare_messages(tags, std::optional<FieldLens<0>>(FieldLens<0>{{}}), \
                             a.{unknown}, std::optional<FieldLens<0>>(FieldLens<0>{{}}), \
                             b.{unknown}, "
                        ),
                        compare,
                    )
                    .with_param("std::size_t", "index"),
                )
                .with_literal("if (order) {")
                .with_semi("    return *order")
                .with_literal("}")
                .with_semi(format!("return a.{unknown} <=> b.{unknown}"));
        }
        let codecs: Vec<&str> = members
            .iter()
            .map(|member: &MessageMember<'_>| member.codec.as_str())
            .collect();
        let fields = |message: &str| -> String {
            members
                .iter()
                .map(|member: &MessageMember<'_>| format!("{message}.{}", member.ident))
                .collect::<Vec<String>>()
                .join(", ")
        };
        let lens: String = format!("std::optional<FieldLens<{}>>", members.len());
        Block::default()
            .with_literal("const auto lens = [](const Value& value) {")
            .with_statement(Indented::new(Block::default().with_semi(format!(
                "return field_lens<{}>({})",
                codecs.join(", "),
                fields("value")
            ))))
            .with_semi("}")
            .with_semi(format!("const {lens} a_lens = lens(a)"))
            .with_semi(format!("const {lens} b_lens = lens(b)"))
            .with_statement(
                LambdaCall::new(
                    format!(
                        "const std::optional<std::strong_ordering> order = \
                         compare_messages(tags, a_lens, a.{unknown}, b_lens, b.{unknown}, "
                    ),
                    compare,
                )
                .with_param("std::size_t", "index"),
            )
            .with_literal("if (order) {")
            .with_semi("    return *order")
            .with_literal("}")
            .with_semi(format!(
                "return compare_each(std::tie({}, a.{unknown}), std::tie({}, b.{unknown}))",
                fields("a"),
                fields("b")
            ))
    }

    /// Gets the body of the `read` function of a message, with its `members` by tag.
    ///
    /// # Note
    /// - A field with a tag the message doesn't know is kept.
    fn message_read(&self, members: &[MessageMember<'_>], levels: CodecLevels) -> Block {
        let mut block: Block = levels.enter();
        for member in members {
            block.add_semi(format!("value.{}.reset()", member.ident));
        }
        block.add_semi(format!("value.{}.clear()", Self::UNKNOWN_FIELDS));
        let unknown: String = format!(
            "return add_unknown_field(tag, field, value.{})",
            Self::UNKNOWN_FIELDS
        );
        let body: Block = if members.is_empty() {
            Block::default().with_semi(unknown)
        } else {
            let mut switch: SwitchStatement = SwitchStatement::from("tag");
            for member in members {
                switch.add_switch_case(
                    SwitchCase::from(member.tag.to_string())
                        .with_semi(format!(
                            "return read_value<{}>(field, value.{}.emplace(){})",
                            member.codec,
                            member.ident,
                            levels.arg()
                        ))
                        .with_break(false),
                );
            }
            switch.add_switch_case(SwitchCase::default().with_semi(unknown).with_break(false));
            Block::default().with_statement(switch)
        };
        block.with_statement(
            LambdaCall::new("return read_message(bytes, ", body)
                .with_param("std::uint16_t", "tag")
                .with_param("Bytes", "field"),
        )
    }
}

impl CppGenerator {
    //! Message JSON

    /// Gets the body of the `write_json` function of a message.
    ///
    /// # Note
    /// - The fields are in their declared order, then the fields the message doesn't know.
    fn message_write_json(&self, members: &[MessageMember<'_>]) -> Block {
        let mut block: Block = Block::default()
            .with_semi("out.put('{')")
            .with_semi("bool first = true");
        for member in members {
            let ident: &str = member.ident.as_str();
            block.add_literal(format!("if (value.{ident}) {{"));
            block.add_statement(Indented::new(
                Block::default()
                    .with_semi("out.comma(first)")
                    .with_semi(format!("out.key(\"{}\")", member.name))
                    .with_statement(Check::new(format!(
                        "{}::write_json(out, *value.{ident})",
                        member.codec
                    ))),
            ));
            block.add_literal("}");
        }
        block.add_semi(format!(
            "write_unknown_fields(out, value.{}, first)",
            Self::UNKNOWN_FIELDS
        ));
        block.add_semi("out.put('}')");
        block.with_semi("return Error::None")
    }

    /// Gets the body of the `read_json` function of a message.
    ///
    /// # Note
    /// - A field is by its name, or by its tag number with its encoded value in base 64.
    /// - A tag number the message doesn't know is kept, and any other name is skipped.
    fn message_read_json(&self, members: &[MessageMember<'_>], levels: CodecLevels) -> Block {
        let arg: &str = levels.arg();
        let mut block: Block = levels.enter();
        let mut keys: Block = Block::default();
        for (index, member) in members.iter().enumerate() {
            let ident: &str = member.ident.as_str();
            block.add_semi(format!("value.{ident}.reset()"));
            keys.add_literal(format!("if (key == \"{}\") {{", member.name));
            keys.add_semi(format!(
                "    return read_json_slot<{}>(in, value.{ident}, seen[{index}]{arg})",
                member.codec
            ));
            keys.add_literal("}");
            keys.add_literal(format!("if (key == \"{}\") {{", member.tag));
            keys.add_semi(format!(
                "    return read_json_encoded_slot<{}>(in, value.{ident}, seen[{index}]{arg})",
                member.codec
            ));
            keys.add_literal("}");
        }
        block.add_semi(format!("value.{}.clear()", Self::UNKNOWN_FIELDS));
        if !members.is_empty() {
            block.add_semi(format!("std::array<bool, {}> seen = {{}}", members.len()));
        }
        block.add_semi("std::vector<UnknownField> unknown");
        keys.add_semi("return read_json_unknown_field(in, key, unknown)");
        block.add_statement(
            LambdaCall::new("const Error error = read_object(in, ", keys)
                .with_param("std::string_view", "key"),
        );
        block.add_literal("if (error != Error::None) {");
        block.add_semi("    return error");
        block.add_literal("}");
        block.add_literal(format!(
            "if (!value.{}.assign_unsorted(std::move(unknown))) {{",
            Self::UNKNOWN_FIELDS
        ));
        block.add_semi("    return Error::RepeatedField");
        block.add_literal("}");
        block.with_semi("return Error::None")
    }
}
