use super::gen_message::MessageMember;
use super::gen_struct::StructMember;
use crate::FieldLayout;
use crate::cpp::{CppGenerator, FormFunction, ProjectContext};
use code_gen::{Block, WithStatements};
use proto_packet_tree::{TypeTag, WithDeprecated, WithTypeTag};

impl CppGenerator {
    //! Element Setters

    /// Gets the setter of an element of the `member` of a struct mut or buf, if it is an array in
    /// the header.
    ///
    /// # Note
    /// - The element is set in place, and an absent optional array has no elements.
    pub(super) fn header_element_setter(
        &self,
        cx: &ProjectContext,
        member: &StructMember<'_>,
    ) -> Option<FormFunction> {
        let FieldLayout::Bytes { offset, .. } = member.layout else {
            return None;
        };
        let presence: String = self.presence_args(member.presence);
        self.header_element_setter_start(cx, member)
            .map(|setter: FormFunction| {
                setter.with_body(Block::default().with_semi(format!(
                    "return proto_packet::codec::set_array_element<{}>(encoded_, {offset}, index, \
                 value{presence})",
                    member.form_codec
                )))
            })
    }

    /// Gets the setter of an element of the `member` without its body, if it is an array in the
    /// header of a struct.
    pub(super) fn header_element_setter_start(
        &self,
        cx: &ProjectContext,
        member: &StructMember<'_>,
    ) -> Option<FormFunction> {
        if !matches!(member.layout, FieldLayout::Bytes { .. }) {
            return None;
        }
        let type_tag: &TypeTag = member.field.base_type_tag();
        let TypeTag::Array { base, .. } = type_tag else {
            return None;
        };
        let name: &str = Self::LANGUAGE.field_name(member.field);
        Some(
            self.element_setter_start(
                cx,
                name,
                type_tag,
                base,
                format!(" Sets the element at the `index` of the `{name}` field, in place."),
            )
            .with_deprecated(member.field.is_deprecated()),
        )
    }

    /// Gets the element setters of the `member` of a struct buf, if it is in the tail.
    pub(super) fn tail_element_setters(
        &self,
        cx: &ProjectContext,
        member: &StructMember<'_>,
    ) -> Vec<FormFunction> {
        let FieldLayout::Tail { ends, count, index } = member.layout else {
            return Vec::default();
        };
        let field: String = format!(
            "proto_packet::codec::TailField(encoded_, {ends}, {}, {index}{})",
            count + 1,
            self.presence_args(member.presence)
        );
        self.rewritten_element_setters(
            cx,
            Self::LANGUAGE.field_name(member.field),
            member.field.base_type_tag(),
            &member.form_codec,
            &field,
            member.field.is_deprecated(),
        )
    }

    /// Gets the element setters of the `member` of a message buf.
    pub(super) fn message_element_setters(
        &self,
        cx: &ProjectContext,
        member: &MessageMember<'_>,
    ) -> Vec<FormFunction> {
        let field: String = format!(
            "proto_packet::codec::MessageField(encoded_, {})",
            member.tag
        );
        self.rewritten_element_setters(
            cx,
            Self::LANGUAGE.field_name(member.field),
            member.field.type_tag(),
            &member.form_codec,
            &field,
            member.field.is_deprecated(),
        )
    }

    /// Gets the setters of the elements of the field with the `name`, if it is a collection.
    ///
    /// # Note
    /// - The field has the `type_tag` and the `codec`, and the `field` expression is where it is.
    /// - The setters write the field again, from the encodings of its other elements.
    fn rewritten_element_setters(
        &self,
        cx: &ProjectContext,
        name: &str,
        type_tag: &TypeTag,
        codec: &str,
        field: &str,
        is_deprecated: bool,
    ) -> Vec<FormFunction> {
        let call = |function: &str, args: &str| {
            Block::default().with_semi(format!(
                "return proto_packet::codec::{function}<{codec}>({field}, {args})"
            ))
        };
        let functions: Vec<FormFunction> = match type_tag {
            TypeTag::List { base } | TypeTag::Array { base, .. } => vec![
                self.element_setter_start(
                    cx,
                    name,
                    type_tag,
                    base,
                    format!(" Sets the element at the `index` of the `{name}` field."),
                )
                .with_body(call("set_element", "index, value")),
            ],
            TypeTag::Set { base } => vec![
                self.element_editor(
                    cx,
                    self.element_setter_ident(name, type_tag),
                    ("value", "S", base),
                    format!(
                        " Adds the `value` to the `{name}` field. Gets if it wasn't in the set."
                    ),
                )
                .with_body(call("add_element", "value")),
                self.element_editor(
                    cx,
                    self.element_remover_ident(name, type_tag),
                    ("value", "S", base),
                    format!(
                        " Removes the `value` from the `{name}` field. Gets if it was in the set."
                    ),
                )
                .with_body(call("remove_element", "value")),
            ],
            TypeTag::Map { key, value } => {
                let setter: FormFunction = FormFunction::new(
                    "proto_packet::Error",
                    self.element_setter_ident(name, type_tag),
                )
                .with_comments([format!(
                    " Sets the value of the `key` of the `{name}` field."
                )]);
                let setter: FormFunction = self.with_source_param(cx, setter, "key", "K", key);
                vec![
                    self.with_source_param(cx, setter, "value", "S", value)
                        .with_body(call("set_map_entry", "key, value")),
                    self.element_editor(
                        cx,
                        self.element_remover_ident(name, type_tag),
                        ("key", "K", key),
                        format!(
                            " Removes the `key` from the `{name}` field. Gets if it was in the map."
                        ),
                    )
                    .with_body(call("remove_map_entry", "key")),
                ]
            }
            TypeTag::General(_)
            | TypeTag::Integer(_)
            | TypeTag::Float(_)
            | TypeTag::Fixed(_)
            | TypeTag::Probability(_)
            | TypeTag::Time(_)
            | TypeTag::Named(_)
            | TypeTag::Option { .. } => Vec::default(),
        };
        functions
            .into_iter()
            .map(|function: FormFunction| function.with_deprecated(is_deprecated))
            .collect()
    }

    /// Gets the setter of an element of a list or an array without its body.
    ///
    /// # Note
    /// - The field has the `name` and the `type_tag`, and its elements have the `base` type.
    fn element_setter_start(
        &self,
        cx: &ProjectContext,
        name: &str,
        type_tag: &TypeTag,
        base: &TypeTag,
        comment: String,
    ) -> FormFunction {
        let setter: FormFunction = FormFunction::new(
            "proto_packet::Error",
            self.element_setter_ident(name, type_tag),
        )
        .with_comments([comment])
        .with_param("std::size_t", "index");
        self.with_source_param(cx, setter, "value", "S", base)
    }

    /// Gets the function with the `name` that adds or removes an element or an entry, without its
    /// body.
    ///
    /// # Note
    /// - The `param` is its name, the template type of a source and the type of the value.
    /// - The function gets if it changed the field.
    fn element_editor(
        &self,
        cx: &ProjectContext,
        name: String,
        param: (&str, &'static str, &TypeTag),
        comment: String,
    ) -> FormFunction {
        let (param, template, type_tag): (&str, &'static str, &TypeTag) = param;
        let editor: FormFunction =
            FormFunction::new("proto_packet::Result<bool>", name).with_comments([comment]);
        self.with_source_param(cx, editor, param, template, type_tag)
    }
}
