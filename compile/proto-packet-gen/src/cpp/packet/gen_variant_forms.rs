use super::gen_forms::FormType;
use super::gen_variant::VariantMember;
use crate::cpp::{CppGenerator, FormClass, FormFunction, FormsCode, ProjectContext};
use code_gen::{Block, WithStatements};
use proto_packet_tree::{QualifiedNameRef, Variant, VariantCase, WithCaseName, WithDeprecated};

impl CppGenerator {
    //! Variant Forms

    /// Gets the forms of the `variant` with the linked `name` & the `members`.
    ///
    /// # Note
    /// - A variant has a ref & a buf, & a builder if it `has_builder`.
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
        for member in members {
            let case_name: &str = Self::LANGUAGE.case_name(member.case);
            let schema_name: &str = member.case.case_name().value();
            let tag: u16 = member.tag;
            let is_deprecated: bool = member.case.is_deprecated();
            match (&member.form_codec, member.case.type_tag()) {
                (Some(codec), Some(type_tag)) => {
                    ref_class.add_function(
                        FormFunction::new(
                            format!("std::optional<{}>", self.ref_type(cx, type_tag)),
                            self.prefixed_ident("as", case_name),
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
                    ref_class.add_function(
                        FormFunction::new("bool", self.prefixed_ident("is", case_name))
                            .with_deprecated(is_deprecated)
                            .with_comments([format!(
                                " Checks if the variant is the `{schema_name}` case."
                            )])
                            .with_tail(" const noexcept")
                            .with_body(
                                Block::default().with_semi(format!("return tag() == {tag}")),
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
        if has_builder {
            let cases: Vec<&VariantCase> = self.alternative_cases(cx, name, variant);
            forms.add_statement(self.variant_builder(cx, &ty, &cases));
        }
        forms
    }
}
