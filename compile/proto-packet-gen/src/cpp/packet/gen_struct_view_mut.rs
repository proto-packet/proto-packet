use super::gen_forms::FormType;
use super::gen_struct::StructMember;
use crate::FieldLayout;
use crate::cpp::{CppGenerator, FormClass, FormFunction, Indented, ProjectContext};
use code_gen::{Block, WithStatements};
use proto_packet_tree::{TypeTag, WithDeprecated, WithTypeTag};

impl CppGenerator {
    //! Struct View Muts

    /// Gets the view mut of the struct `ty` with the `members`.
    ///
    /// # Note
    /// - A view mut is of a native struct or of a mut, and a buf gives the mut of its bytes.
    /// - It sets the fields in the header, like a mut, and the elements of their arrays.
    /// - A struct with no fields in the header has a view mut with no setters.
    pub(super) fn struct_view_mut(
        &self,
        cx: &ProjectContext,
        ty: &FormType,
        members: &[StructMember<'_>],
    ) -> FormClass {
        let form: String = ty.form("ViewMut");
        let mut_form: String = ty.form("Mut");
        let mut class: FormClass = FormClass::new(form.as_str())
            .with_deprecated(ty.is_deprecated)
            .with_comment(format!(
                " The fixed-size fields of a `{}`, of its mut or of its buf, which it sets in place.",
                ty.name
            ))
            .with_comment(" It refers to the value or the bytes, which outlive it.");
        class.add_public(self.view_mut_constructor(
            &form,
            (
                "Creates a view mut of the `value`.",
                &format!("{}& value", ty.name),
            ),
            "native_(&value)",
        ));
        class.add_public(self.view_mut_constructor(
            &form,
            (
                "Creates a view mut of the bytes of the `encoded` mut.",
                &format!("{mut_form} encoded"),
            ),
            "encoded_(encoded)",
        ));
        class.add_public(self.view_mut_constructor(
            &form,
            (
                "Creates a view mut of the bytes of the `buf`.",
                &format!("{}& buf", ty.form("Buf")),
            ),
            "encoded_(buf.as_mut())",
        ));
        let view_form: String = ty.form("View");
        class.add_public(
            Block::default()
                .with_literal("/// Gets the view.")
                .with_literal(format!("{view_form} as_view() const noexcept {{"))
                .with_statement(Indented::new(Block::default().with_semi(format!(
                    "return native_ != nullptr ? {view_form}(*native_) : \
                     {view_form}(encoded_.as_ref())"
                ))))
                .with_literal("}"),
        );
        for member in members {
            if !matches!(member.layout, FieldLayout::Tail { .. }) {
                for setter in self.view_mut_setters(cx, member) {
                    class.add_function(setter);
                }
            }
        }
        class.add_private(
            Block::default()
                .with_semi(format!("{}* native_ = nullptr", ty.name))
                .with_semi(format!("{mut_form} encoded_")),
        );
        class
    }

    /// Gets the constructor of the view mut `form` with the `param`, which sets the `member`.
    ///
    /// # Note
    /// - The `param` is the doc comment and the parameter.
    fn view_mut_constructor(&self, form: &str, param: (&str, &str), member: &str) -> Block {
        let (comment, param): (&str, &str) = param;
        Block::default()
            .with_literal(format!("/// {comment}"))
            .with_literal(format!("{form}({param}) noexcept"))
            .with_statement(Indented::new(
                Block::default().with_literal(format!(": {member} {{}}")),
            ))
    }

    /// Gets the setters of the `member` in the header of a view mut.
    ///
    /// # Note
    /// - A field of a native struct is set from any source, as encoding and decoding it would.
    /// - A setter of a native struct that fails changes nothing, as a setter of a mut.
    fn view_mut_setters(
        &self,
        cx: &ProjectContext,
        member: &StructMember<'_>,
    ) -> Vec<FormFunction> {
        let name: &str = Self::LANGUAGE.field_name(member.field);
        let ident: &str = member.ident.as_str();
        let codec: &str = member.form_codec.as_str();
        let is_optional: bool = member.presence.is_optional();
        let value_tag: &TypeTag = if is_optional {
            member.field.base_type_tag()
        } else {
            member.field.type_tag()
        };
        let is_deprecated: bool = member.field.is_deprecated();
        let set: String = self.prefixed_ident("set", name);
        let mut setters: Vec<FormFunction> = vec![
            self.setter(cx, set.clone(), value_tag)
                .with_deprecated(is_deprecated)
                .with_comments([format!(" Sets the `{name}` field.")])
                .with_body(self.view_mut_body(
                    &[format!(
                        "return proto_packet::codec::assign_source<{codec}>(native_->{ident}, value)"
                    )],
                    format!("return encoded_.{set}(value)"),
                )),
        ];
        if is_optional {
            let clear: String = self.prefixed_ident("clear", name);
            setters.push(
                FormFunction::new("void", clear.as_str())
                    .with_deprecated(is_deprecated)
                    .with_comments([format!(" Clears the `{name}` field, so it is absent.")])
                    .with_body(self.view_mut_body(
                        &[format!("native_->{ident}.reset()"), "return".to_string()],
                        format!("encoded_.{clear}()"),
                    )),
            );
        }
        if let Some(setter) = self.header_element_setter_start(cx, member) {
            let at: String = self.element_setter_ident(name, member.field.base_type_tag());
            setters.push(setter.with_body(self.view_mut_body(
                &[format!(
                    "return proto_packet::codec::set_native_element<{codec}>(native_->{ident}, \
                     index, value)"
                )],
                format!("return encoded_.{at}(index, value)"),
            )));
        }
        setters
    }

    /// Gets the body of a function of a view mut, which runs the `native` statements on a native
    /// struct, and the `encoded` statement on a mut.
    fn view_mut_body(&self, native: &[String], encoded: String) -> Block {
        let mut block: Block = Block::default().with_literal("if (native_ != nullptr) {");
        for statement in native {
            block.add_semi(format!("    {statement}"));
        }
        block.with_literal("}").with_semi(encoded)
    }
}
