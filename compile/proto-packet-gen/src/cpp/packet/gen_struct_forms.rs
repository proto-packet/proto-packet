use super::gen_forms::FormType;
use super::gen_struct::StructMember;
use crate::cpp::{CppGenerator, FormClass, FormFunction, FormsCode, ProjectContext};
use crate::{FieldLayout, FieldPresence};
use code_gen::cpp::{Class, Field, WithComments};
use code_gen::{Block, WithStatements};
use proto_packet_tree::{QualifiedNameRef, TypeTag, WithDeprecated, WithTypeTag};

impl CppGenerator {
    //! Struct Forms

    /// Gets the forms of the struct with the linked `name` & the `members`.
    ///
    /// # Note
    /// - A struct has a ref, a mut, a buf & a view mut, & a builder unless it is its own builder.
    /// - A mut sets the fields in the header, whose sizes can't change.
    pub(super) fn struct_forms(
        &self,
        cx: &ProjectContext,
        name: QualifiedNameRef<'_>,
        members: &[StructMember<'_>],
    ) -> FormsCode {
        let ty: FormType = self.form_type(cx, name);
        let mut forms: FormsCode = FormsCode::default();
        let mut ref_class: FormClass = self.ref_class(&ty);
        let mut mut_class: FormClass = self.mut_class(&ty);
        let mut buf_class: FormClass = self.buf_class(&ty, true);
        let mut view_class: FormClass = self.view_class(&ty, true);
        for member in members {
            ref_class.add_function(self.struct_getter(cx, member));
            view_class.add_function(self.struct_view_getter(cx, member));
            if !matches!(member.layout, FieldLayout::Tail { .. }) {
                for setter in self.struct_setters(cx, member) {
                    mut_class.add_function(setter);
                }
                if let Some(setter) = self.header_element_setter(cx, member) {
                    mut_class.add_function(setter);
                }
            }
            for setter in self.struct_setters(cx, member) {
                buf_class.add_function(setter);
            }
            if let Some(setter) = self.header_element_setter(cx, member) {
                buf_class.add_function(setter);
            }
            for setter in self.tail_element_setters(cx, member) {
                buf_class.add_function(setter);
            }
        }
        forms.add_class(ref_class);
        forms.add_class(mut_class);
        forms.add_class(buf_class);
        forms.add_class(view_class);
        forms.add_class(self.struct_view_mut(cx, &ty, members));
        if !cx.is_self_built(name) {
            forms.add_statement(self.struct_builder(cx, &ty, members));
        }
        forms
    }

    /// Gets the getter of the `member` in a shared view.
    fn struct_view_getter(&self, cx: &ProjectContext, member: &StructMember<'_>) -> FormFunction {
        let getter: String = self.getter_ident(&member.ident);
        let codec: &str = member.form_slot_codec.as_str();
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
        FormFunction::new(self.view_type(cx, member.field.type_tag()), getter)
            .with_deprecated(member.field.is_deprecated())
            .with_comments(self.member_docs(member.field))
            .with_tail(" const noexcept")
            .with_body(body)
    }

    /// Gets the getter of the `member` in a ref.
    ///
    /// # Note
    /// - An optional field is absent when its presence bit is clear, or when it is zeros or empty.
    fn struct_getter(&self, cx: &ProjectContext, member: &StructMember<'_>) -> FormFunction {
        let mut body: Block = Block::default();
        if let FieldPresence::Bit { offset, bit } = member.presence {
            body.add_literal(format!("if ((encoded_[{offset}] & {}U) == 0) {{", 1 << bit));
            body.add_semi("    return std::nullopt");
            body.add_literal("}");
        }
        let codec: &str = match member.presence {
            FieldPresence::Zero | FieldPresence::Empty => member.form_slot_codec.as_str(),
            FieldPresence::Required | FieldPresence::Bit { .. } => member.form_codec.as_str(),
        };
        body.add_semi(match member.layout {
            FieldLayout::Bytes { offset, size } => format!(
                "return proto_packet::codec::read_ref<{codec}>(encoded_.subspan({offset}, {size}))"
            ),
            FieldLayout::Bit { offset, bit } => {
                format!("return (encoded_[{offset}] & {}U) != 0", 1 << bit)
            }
            FieldLayout::Tail { ends, count, index } => format!(
                "return proto_packet::codec::read_ref<{codec}>(proto_packet::codec::entry_at(\
                 encoded_.subspan({ends}), {}, {index}))",
                count + 1
            ),
        });
        FormFunction::new(
            self.ref_type(cx, member.field.type_tag()),
            self.getter_ident(&member.ident),
        )
        .with_deprecated(member.field.is_deprecated())
        .with_comments(self.member_docs(member.field))
        .with_tail(" const noexcept")
        .with_body(body)
    }

    /// Gets the setter of the `member`, & the function that clears it if it is optional.
    ///
    /// # Note
    /// - A field in the header is set in place, & an optional one sets its presence bit.
    /// - A field in the tail moves the entries after it, unless its size is the same.
    fn struct_setters(&self, cx: &ProjectContext, member: &StructMember<'_>) -> Vec<FormFunction> {
        let name: &str = Self::LANGUAGE.field_name(member.field);
        let is_optional: bool = member.presence.is_optional();
        let value_tag: &TypeTag = if is_optional {
            member.field.base_type_tag()
        } else {
            member.field.type_tag()
        };
        let codec: &str = member.form_codec.as_str();
        let presence: String = self.presence_args(member.presence);
        let (set, clear): (String, String) = match member.layout {
            FieldLayout::Bytes { offset, size } => (
                format!(
                    "return proto_packet::codec::set_fixed<{codec}>(encoded_, {offset}, value\
                     {presence})"
                ),
                format!("proto_packet::codec::clear_fixed(encoded_, {offset}, {size}{presence})"),
            ),
            FieldLayout::Bit { offset, bit } => (
                format!(
                    "return proto_packet::codec::set_bit(encoded_, {offset}, {}U, value{presence})",
                    1 << bit
                ),
                format!(
                    "proto_packet::codec::clear_bit(encoded_, {offset}, {}U{presence})",
                    1 << bit
                ),
            ),
            FieldLayout::Tail { ends, count, index } => (
                format!(
                    "return proto_packet::codec::set_entry<{codec}>(encoded_, {ends}, {}, {index}, \
                     value{presence})",
                    count + 1
                ),
                format!(
                    "proto_packet::codec::clear_entry(encoded_, {ends}, {}, {index}{presence})",
                    count + 1
                ),
            ),
        };
        let is_deprecated: bool = member.field.is_deprecated();
        let mut setters: Vec<FormFunction> = vec![
            self.setter(cx, self.prefixed_ident("set", name), value_tag)
                .with_deprecated(is_deprecated)
                .with_comments([format!(" Sets the `{name}` field.")])
                .with_body(Block::default().with_semi(set)),
        ];
        if is_optional {
            setters.push(
                FormFunction::new("void", self.prefixed_ident("clear", name))
                    .with_deprecated(is_deprecated)
                    .with_comments([format!(" Clears the `{name}` field, so it is absent.")])
                    .with_body(Block::default().with_semi(clear)),
            );
        }
        setters
    }

    /// Gets the last arguments of a setter of a field with the `presence`: its presence bit, if any.
    ///
    /// (ex: `, 43, 1U`)
    pub(super) fn presence_args(&self, presence: FieldPresence) -> String {
        match presence {
            FieldPresence::Bit { offset, bit } => format!(", {offset}, {}U", 1 << bit),
            FieldPresence::Required | FieldPresence::Zero | FieldPresence::Empty => String::new(),
        }
    }

    /// Gets the builder of the struct `ty` with the `members`.
    fn struct_builder(
        &self,
        cx: &ProjectContext,
        ty: &FormType,
        members: &[StructMember<'_>],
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
                false,
            );
            for comment in self.member_docs(member.field) {
                field.add_comment(comment);
            }
            class.add_field(field);
        }
        class
    }
}
