use crate::cpp::{
    Check, CppGenerator, FunctionDef, Indented, LambdaCall, ProjectContext, Specialization,
    TypeCode,
};
use code_gen::cpp::{Access, Class, Field, SwitchCase, SwitchStatement, WithAccess, WithComments};
use code_gen::{Block, Statement, WithStatements};
use proto_packet_tree::{
    Message, MessageField, QualifiedNameRef, TypeDec, WithFieldName, WithTypeTag,
};

/// A field of a message, with what its code needs.
struct MessageMember<'a> {
    /// The C++ identifier.
    ident: String,

    /// The name in the schema, which is its name in JSON.
    name: &'a str,

    /// The tag number.
    tag: u16,

    /// The codec of its value.
    codec: String,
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
            .with_base("Traits")
            .with_body(self.tagged_codec_body(cpp_type.as_str(), &tags));
        let operators: Vec<Box<dyn Statement>> = vec![
            Box::new(self.equal_operator(cpp_name, self.message_equal(&members))),
            Box::new(self.compare_operator(cpp_name, self.compare_by_bytes(cpp_type.as_str()))),
        ];
        let json_write: Block = self.message_write_json(&members);
        let json_read: Block = self.message_read_json(&members);
        members.sort_by_key(|member: &MessageMember<'_>| member.tag);
        let functions: Vec<Box<dyn Statement>> = vec![
            self.codec_function(&cpp_type, "measure", self.message_measure(&members)),
            self.codec_function(&cpp_type, "write", self.message_write(&members)),
            self.codec_function(&cpp_type, "read", self.message_read(&members)),
            self.codec_function(&cpp_type, "write_json", json_write),
            self.codec_function(&cpp_type, "read_json", json_read),
        ]
        .into_iter()
        .map(|function: FunctionDef| Box::new(function) as Box<dyn Statement>)
        .collect();
        TypeCode {
            native: self.spaced(native),
            codec,
            operators: self.spaced(operators),
            functions: self.spaced(functions),
        }
    }

    /// Gets the C++ struct of the `message`.
    ///
    /// # Note
    /// - Each field is optional, & the struct keeps the fields it doesn't know.
    fn message_class(&self, cx: &ProjectContext, type_dec: &TypeDec, message: &Message) -> Class {
        let mut class: Class = Class::from(Self::LANGUAGE.type_name(type_dec)).with_struct(true);
        for comment in self.type_docs(type_dec) {
            class.add_comment(comment);
        }
        for field in message.fields() {
            let member_type: String = self.member_type(cx, field.type_tag(), field.is_boxed());
            let mut member: Field = Field::from((
                self.message_field_ident(field),
                format!("std::optional<{member_type}>"),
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

    /// Gets the body of the declaration of the codec of a message or a variant with the `tags`.
    pub(crate) fn tagged_codec_body(&self, cpp_type: &str, tags: &[u16]) -> Block {
        let tags: Vec<String> = tags.iter().map(u16::to_string).collect();
        Block::default()
            .with_semi(format!("using Value = {cpp_type}"))
            .with_empty_line()
            .with_semi(format!(
                "static constexpr std::array<std::uint16_t, {}> tags = {{{}}}",
                tags.len(),
                tags.join(", ")
            ))
            .with_empty_line()
            .with_statement(self.codec_function_decs(false))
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

    /// Gets the body of the `measure` function of a message, with its `members` by tag.
    fn message_measure(&self, members: &[MessageMember<'_>]) -> Block {
        let mut block: Block = Block::default()
            .with_statement(Check::new("enter_level(levels)"))
            .with_semi("MessageSize size");
        for member in members {
            let ident: &str = member.ident.as_str();
            block.add_literal(format!("if (value.{ident}) {{"));
            block.add_statement(Indented(Block::default().with_statement(Check::new(
                format!(
                    "{}::measure(*value.{ident}, size.add({}), levels)",
                    member.codec, member.tag
                ),
            ))));
            block.add_literal("}");
        }
        block.add_statement(Check::new(format!(
            "size.add_unknown(value.{}, tags)",
            Self::UNKNOWN_FIELDS
        )));
        block.with_semi("return size.finish(len)")
    }

    /// Gets the body of the `write` function of a message, with its `members` by tag.
    ///
    /// # Note
    /// - Each field is counted, then the header is written, then the fields in tag order.
    fn message_write(&self, members: &[MessageMember<'_>]) -> Block {
        let mut block: Block = Block::default().with_semi(format!(
            "MessageWriter writer(out, value.{})",
            Self::UNKNOWN_FIELDS
        ));
        for member in members {
            block.add_semi(format!(
                "writer.add({}, value.{}.has_value())",
                member.tag, member.ident
            ));
        }
        block.add_semi("writer.start()");
        for member in members {
            let ident: &str = member.ident.as_str();
            block.add_literal(format!("if (value.{ident}) {{"));
            block.add_semi(format!(
                "    writer.end({}::write(*value.{ident}, writer.begin({})))",
                member.codec, member.tag
            ));
            block.add_literal("}");
        }
        block.with_semi("return writer.finish()")
    }

    /// Gets the body of the `read` function of a message, with its `members` by tag.
    ///
    /// # Note
    /// - A field with a tag the message doesn't know is kept.
    fn message_read(&self, members: &[MessageMember<'_>]) -> Block {
        let mut block: Block = Block::default().with_statement(Check::new("enter_level(levels)"));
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
                            "return {}::read(field, value.{}.emplace(), levels)",
                            member.codec, member.ident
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
            block.add_statement(Indented(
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
    /// - A tag number the message doesn't know is kept, & any other name is skipped.
    fn message_read_json(&self, members: &[MessageMember<'_>]) -> Block {
        let mut block: Block = Block::default().with_statement(Check::new("enter_level(levels)"));
        let mut keys: Block = Block::default();
        for member in members {
            let ident: &str = member.ident.as_str();
            block.add_semi(format!("value.{ident}.reset()"));
            keys.add_literal(format!("if (key == \"{}\") {{", member.name));
            keys.add_semi(format!(
                "    return read_json_slot<{}>(in, value.{ident}, levels)",
                member.codec
            ));
            keys.add_literal("}");
            keys.add_literal(format!("if (key == \"{}\") {{", member.tag));
            keys.add_semi(format!(
                "    return read_json_encoded_slot<{}>(in, value.{ident}, levels)",
                member.codec
            ));
            keys.add_literal("}");
        }
        block.add_semi(format!("value.{}.clear()", Self::UNKNOWN_FIELDS));
        keys.add_semi(format!(
            "return read_json_unknown_field(in, key, value.{})",
            Self::UNKNOWN_FIELDS
        ));
        block.with_statement(
            LambdaCall::new("return read_object(in, ", keys).with_param("std::string_view", "key"),
        )
    }
}
