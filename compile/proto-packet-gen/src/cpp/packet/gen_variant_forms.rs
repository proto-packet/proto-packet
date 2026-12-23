use super::gen_forms::FormType;
use super::gen_variant::VariantMember;
use crate::cpp::{CppGenerator, FormClass, FormFunction, FormsCode, Indented, ProjectContext};
use code_gen::cpp::{SwitchCase, SwitchStatement};
use code_gen::{Block, WithStatements};
use proto_packet_tree::{QualifiedNameRef, Variant, VariantCase, WithCaseName, WithDeprecated};

impl CppGenerator {
    //! Variant Forms

    /// Gets the forms of the `variant` with the linked `name` and the `members`.
    ///
    /// # Note
    /// - A variant has a ref, a buf and a view, and a builder if it `has_builder`.
    /// - A ref gets the value of a case if the variant is that case.
    /// - A buf sets the case, which writes the bytes again.
    pub(super) fn variant_forms(
        &self,
        cx: &ProjectContext,
        name: QualifiedNameRef<'_>,
        variant: &Variant,
        members: &[VariantMember<'_>],
        has_builder: bool,
    ) -> FormsCode {
        let ty: FormType = self.form_type(cx, name);
        let mut forms: FormsCode = FormsCode::default();
        let mut ref_class: FormClass = self.ref_class(&ty);
        ref_class.add_function(
            FormFunction::new("std::uint16_t", "tag")
                .with_comments([" Gets the tag number of the case."])
                .with_tail(" const noexcept")
                .with_body(
                    Block::default()
                        .with_semi("return proto_packet::detail::load_u16(encoded_.data())"),
                ),
        );
        ref_class.add_function(
            FormFunction::new("proto_packet::Bytes", "value_bytes")
                .with_comments([" Gets the encoded value of the case, after its tag number."])
                .with_tail(" const noexcept")
                .with_body(Block::default().with_semi("return encoded_.subspan(2)")),
        );
        let mut buf_class: FormClass = self.buf_class(&ty, false);
        let mut view_class: FormClass = self.view_class(&ty, false);
        view_class.add_function(
            FormFunction::new("std::uint16_t", "tag")
                .with_comments([" Gets the tag number of the case."])
                .with_tail(" const noexcept")
                .with_body(self.variant_view_tag(members)),
        );
        for (index, member) in members.iter().enumerate() {
            let case_name: &str = Self::LANGUAGE.case_name(member.case);
            let schema_name: &str = member.case.case_name().value();
            let tag: u16 = member.tag;
            let is_deprecated: bool = member.case.is_deprecated();
            match (&member.form_codec, member.case.type_tag()) {
                (Some(codec), Some(type_tag)) => {
                    let getter: String = self.prefixed_ident("as", case_name);
                    ref_class.add_function(
                        FormFunction::new(
                            format!("std::optional<{}>", self.ref_type(cx, type_tag)),
                            getter.as_str(),
                        )
                        .with_deprecated(is_deprecated)
                        .with_comments([format!(
                            " Gets the value of the `{schema_name}` case, if the variant is it."
                        )])
                        .with_tail(" const noexcept")
                        .with_body(Block::default().with_semi(format!(
                            "return proto_packet::codec::read_case<{codec}>(encoded_, {tag})"
                        ))),
                    );
                    view_class.add_function(
                        FormFunction::new(
                            format!("std::optional<{}>", self.view_type(cx, type_tag)),
                            getter.as_str(),
                        )
                        .with_deprecated(is_deprecated)
                        .with_comments([format!(
                            " Gets the value of the `{schema_name}` case, if the variant is it."
                        )])
                        .with_tail(" const noexcept")
                        .with_body(
                            Block::default()
                                .with_literal("if (native_ != nullptr) {")
                                .with_statement(Indented::new(
                                    Block::default()
                                        .with_literal(format!(
                                            "if (const auto* const item = \
                                             std::get_if<{index}>(&native_->value); item != \
                                             nullptr) {{"
                                        ))
                                        .with_semi(format!(
                                            "    return proto_packet::codec::view_native<{codec}>\
                                             (item->value)"
                                        ))
                                        .with_literal("}")
                                        .with_semi("return std::nullopt"),
                                ))
                                .with_literal("}")
                                .with_semi(format!(
                                    "return proto_packet::codec::view_ref<proto_packet::codec::\
                                     Option<{codec}>>(encoded_.{getter}())"
                                )),
                        ),
                    );
                    buf_class.add_function(
                        self.setter(cx, self.prefixed_ident("set", case_name), type_tag)
                            .with_deprecated(is_deprecated)
                            .with_comments([format!(
                                " Sets the variant to the `{schema_name}` case."
                            )])
                            .with_body(Block::default().with_semi(format!(
                                "return proto_packet::codec::set_case<{codec}>(encoded_, {tag}, \
                                 value)"
                            ))),
                    );
                }
                _ => {
                    let check: String = self.prefixed_ident("is", case_name);
                    ref_class.add_function(
                        FormFunction::new("bool", check.as_str())
                            .with_deprecated(is_deprecated)
                            .with_comments([format!(
                                " Checks if the variant is the `{schema_name}` case."
                            )])
                            .with_tail(" const noexcept")
                            .with_body(
                                Block::default().with_semi(format!("return tag() == {tag}")),
                            ),
                    );
                    view_class.add_function(
                        FormFunction::new("bool", check.as_str())
                            .with_deprecated(is_deprecated)
                            .with_comments([format!(
                                " Checks if the variant is the `{schema_name}` case."
                            )])
                            .with_tail(" const noexcept")
                            .with_body(
                                Block::default()
                                    .with_literal("if (native_ != nullptr) {")
                                    .with_semi(format!(
                                        "    return native_->value.index() == {index}"
                                    ))
                                    .with_literal("}")
                                    .with_semi(format!("return encoded_.{check}()")),
                            ),
                    );
                    buf_class.add_function(
                        FormFunction::new("void", self.prefixed_ident("set", case_name))
                            .with_deprecated(is_deprecated)
                            .with_comments([format!(
                                " Sets the variant to the `{schema_name}` case."
                            )])
                            .with_body(Block::default().with_semi(format!(
                                "proto_packet::codec::set_empty_case(encoded_, {tag})"
                            ))),
                    );
                }
            }
        }
        forms.add_class(ref_class);
        forms.add_class(buf_class);
        forms.add_class(view_class);
        if has_builder {
            let cases: Vec<&VariantCase> = self.alternative_cases(cx, name, variant);
            forms.add_statement(self.variant_builder(cx, &ty, &cases));
        }
        forms
    }

    /// Gets the body of `tag()` on a variant view.
    fn variant_view_tag(&self, members: &[VariantMember<'_>]) -> Block {
        let unknown: usize = members.len();
        let unknown_get: String =
            format!("const auto* const unknown = std::get_if<{unknown}>(&native_->value)");
        let unknown_ret: &str = "return unknown != nullptr ? unknown->tag : std::uint16_t{0}";
        let native_body: Block = if members.is_empty() {
            Block::default()
                .with_semi(unknown_get)
                .with_semi(unknown_ret)
        } else {
            let mut switch: SwitchStatement = SwitchStatement::from("native_->value.index()");
            for (index, member) in members.iter().enumerate() {
                switch.add_switch_case(
                    SwitchCase::from(index.to_string())
                        .with_semi(format!("return {}", member.tag))
                        .with_break(false),
                );
            }
            switch.add_switch_case(
                SwitchCase::default()
                    .with_semi(unknown_get)
                    .with_semi(unknown_ret)
                    .with_break(false),
            );
            Block::default().with_statement(switch)
        };
        Block::default()
            .with_literal("if (native_ != nullptr) {")
            .with_statement(Indented::new(native_body))
            .with_literal("}")
            .with_semi("return encoded_.tag()")
    }
}
