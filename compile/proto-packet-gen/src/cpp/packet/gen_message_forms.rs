use super::gen_forms::FormType;
use super::gen_message::MessageMember;
use crate::cpp::{CppGenerator, FormClass, FormFunction, FormsCode, ProjectContext};
use code_gen::cpp::{Class, Field, WithComments};
use code_gen::{Block, WithStatements};
use proto_packet_tree::{QualifiedNameRef, WithDeprecated, WithTypeTag};

impl CppGenerator {
    //! Message Forms

    /// Gets the forms of the message with the linked `name` and the `members`.
    ///
    /// # Note
    /// - A message has a ref, a buf and a builder.
    /// - A buf writes the bytes again when a field is added, removed or changes its size.
    /// - A buf sets the elements of its lists, arrays, sets and maps.
    /// - A buf removes a field by its tag number, and the fields the type doesn't know.
    pub(super) fn message_forms(
        &self,
        cx: &ProjectContext,
        name: QualifiedNameRef<'_>,
        members: &[MessageMember<'_>],
    ) -> FormsCode {
        let ty: FormType = self.form_type(cx, name);
        let mut forms: FormsCode = FormsCode::default();
        let mut ref_class: FormClass = self.ref_class(&ty);
        let mut buf_class: FormClass = self.buf_class(&ty, false);
        let mut view_class: FormClass = self.view_class(&ty, false);
        for member in members {
            let is_deprecated: bool = member.field.is_deprecated();
            ref_class.add_function(self.message_getter(cx, member));
            view_class.add_function(self.message_view_getter(cx, member));
            let field_name: &str = Self::LANGUAGE.field_name(member.field);
            let set: FormFunction = self
                .setter(
                    cx,
                    self.prefixed_ident("set", field_name),
                    member.field.type_tag(),
                )
                .with_deprecated(is_deprecated)
                .with_comments([format!(" Sets the `{field_name}` field.")])
                .with_body(Block::default().with_semi(format!(
                    "return proto_packet::codec::set_field<{}>(encoded_, {}, value)",
                    member.form_codec, member.tag
                )));
            buf_class.add_function(set);
            let clear: FormFunction =
                FormFunction::new("void", self.message_clearer_ident(field_name))
                    .with_deprecated(is_deprecated)
                    .with_comments([format!(
                        " Clears the `{field_name}` field, so it is absent."
                    )])
                    .with_body(Block::default().with_semi(format!(
                        "proto_packet::codec::clear_field(encoded_, {})",
                        member.tag
                    )));
            buf_class.add_function(clear);
            for setter in self.message_element_setters(cx, member) {
                buf_class.add_function(setter);
            }
        }
        self.add_message_removers(&mut buf_class, &ty);
        ref_class.add_function(
            FormFunction::new("proto_packet::UnknownFieldsRef", Self::UNKNOWN_FIELDS)
                .with_comments([" Gets the fields the type doesn't know, by their tag numbers."])
                .with_tail(" const noexcept")
                .with_body(Block::default().with_semi(format!(
                    "return {{proto_packet::MessageRef(proto_packet::detail::trusted, encoded_), \
                     {}::tags}}",
                    ty.codec
                ))),
        );
        view_class.add_function(
            FormFunction::new("proto_packet::UnknownFieldsView", Self::UNKNOWN_FIELDS)
                .with_comments([" Gets the fields the type doesn't know, by their tag numbers."])
                .with_tail(" const noexcept")
                .with_body(
                    Block::default()
                        .with_literal("if (native_ != nullptr) {")
                        .with_semi(format!("    return {{native_->{}}}", Self::UNKNOWN_FIELDS))
                        .with_literal("}")
                        .with_semi(format!("return {{encoded_.{}()}}", Self::UNKNOWN_FIELDS)),
                ),
        );
        forms.add_class(ref_class);
        forms.add_class(buf_class);
        forms.add_class(view_class);
        forms.add_statement(self.message_builder(cx, &ty, members));
        forms
    }

    /// Adds the functions that remove fields to the class of the buf of the message `ty`.
    fn add_message_removers(&self, buf_class: &mut FormClass, ty: &FormType) {
        buf_class.add_function(
            FormFunction::new("bool", Self::ERASE_FIELD)
                .with_comments([
                    " Removes the field with the `tag`, known or not. Returns `true` if there was one.",
                ])
                .with_param("std::uint16_t", "tag")
                .with_body(
                    Block::default()
                        .with_semi("return proto_packet::codec::clear_field(encoded_, tag)"),
                ),
        );
        buf_class.add_function(
            FormFunction::new("void", Self::CLEAR_UNKNOWN_FIELDS)
                .with_comments([
                    " Removes the fields the type doesn't know.",
                    "",
                    " # Note",
                    " - A message in a field keeps its own unknown fields.",
                ])
                .with_body(Block::default().with_semi(format!(
                    "proto_packet::codec::clear_unknown_fields(encoded_, {}::tags)",
                    ty.codec
                ))),
        );
    }

    /// Gets the getter of the `member` in a shared view.
    fn message_view_getter(&self, cx: &ProjectContext, member: &MessageMember<'_>) -> FormFunction {
        let getter: String = self.getter_ident(&member.ident);
        let codec: String = format!("proto_packet::codec::Option<{}>", member.form_codec);
        let body: Block = Block::default()
            .with_literal("if (native_ != nullptr) {")
            .with_semi(format!(
                "    return proto_packet::codec::view_native<{codec}>(native_->{})",
                member.ident
            ))
            .with_literal("}")
            .with_semi(format!(
                "return proto_packet::codec::view_ref<{codec}>(encoded_.{getter}())"
            ));
        FormFunction::new(
            format!(
                "std::optional<{}>",
                self.view_type(cx, member.field.type_tag())
            ),
            getter,
        )
        .with_deprecated(member.field.is_deprecated())
        .with_comments(self.member_docs(member.field))
        .with_tail(" const noexcept")
        .with_body(body)
    }

    /// Gets the getter of the `member` in a ref, which is absent if the message doesn't have it.
    fn message_getter(&self, cx: &ProjectContext, member: &MessageMember<'_>) -> FormFunction {
        FormFunction::new(
            format!(
                "std::optional<{}>",
                self.ref_type(cx, member.field.type_tag())
            ),
            self.getter_ident(&member.ident),
        )
        .with_deprecated(member.field.is_deprecated())
        .with_comments(self.member_docs(member.field))
        .with_tail(" const noexcept")
        .with_body(Block::default().with_semi(format!(
            "return proto_packet::codec::read_field<{}>(encoded_, {})",
            member.form_codec, member.tag
        )))
    }

    /// Gets the builder of the message `ty` with the `members`.
    ///
    /// # Note
    /// - A builder has no unknown fields, since it is written from data.
    fn message_builder(
        &self,
        cx: &ProjectContext,
        ty: &FormType,
        members: &[MessageMember<'_>],
    ) -> Class {
        let mut class: Class = Class::from(ty.class_name("Builder"))
            .with_struct(true)
            .with_comment(format!(
                " The fields of a `{}` to encode, whose values can be borrowed.",
                ty.name
            ));
        for member in members {
            let mut field: Field = self.builder_member(
                cx,
                member.ident.clone(),
                member.field.type_tag(),
                (member.field.is_boxed(), member.field.is_deprecated()),
                true,
            );
            for comment in self.member_docs(member.field) {
                field.add_comment(comment);
            }
            class.add_field(field);
        }
        class
    }
}
