use crate::rust::{
    EmptyCaseContext, Form, RustGenerator, TypeDecContext, VariantCaseContext, VariantContext,
};
use code_gen::rust::{
    Enum as RustEnum, Function, MatchCase, MatchStatement, WithComments, WithGenerics,
};
use code_gen::{Block, WithStatements};

impl RustGenerator {
    //! Variant Builders

    /// Generates the code of the builder of the variant into the `block`.
    pub(crate) fn gen_variant_builder(&self, context: &VariantContext, block: &mut Block) {
        block.add_statement(self.gen_variant_builder_dec(context));
        block.add_empty_line();
        let (encoded_len, len_nested): (Function, Option<Function>) =
            self.gen_len_functions(context, "builder", |len: &mut Function| {
                len.add_statement(self.variant_builder_len(context));
            });
        block.add_statement(self.gen_builder_encoding(
            context,
            encoded_len,
            self.variant_builder_encode(context),
        ));
        block.add_empty_line();
        block.add_statement(self.gen_builder_source(context, len_nested));
    }

    /// Generates the declaration.
    ///
    /// # Note
    /// - A builder is written from data, so it has no case for a case the variant doesn't have.
    fn gen_variant_builder_dec(&self, context: &VariantContext) -> RustEnum {
        let native: String = self.form_ident(context, Form::Native);
        let mut dec: RustEnum = RustEnum::from(self.form_ident(context, Form::Builder))
            .with_comment(format!(
                " A case of a [{native}](super::{native}), to encode without the native variant."
            ));
        if context.is_builder_borrowed() {
            dec.add_generic(Self::BUILDER_LIFETIME);
        }
        self.add_type_attributes(
            &mut dec,
            context.is_deprecated(),
            &["Copy", "Clone", "Debug"],
        );
        for case in self.gen_enum_cases(context, |case: &VariantCaseContext| {
            self.builder_field_type(case, false)
        }) {
            dec.add_case(case);
        }
        dec
    }

    /// Gets the statement of the builder that is the `expression` for the value of each case.
    ///
    /// # Note
    /// - A case without a value is the `empty` expression instead.
    /// - A variant without cases has no builder that can exist, so there is nothing to match.
    fn variant_builder_match<F, E>(
        &self,
        context: &VariantContext,
        expression: F,
        empty: E,
    ) -> MatchStatement
    where
        F: Fn(&VariantCaseContext) -> String,
        E: Fn(&EmptyCaseContext) -> String,
    {
        self.variant_case_match(
            context,
            "*self",
            None,
            |case: &VariantCaseContext| {
                MatchCase::from(format!("Self::{}(ref value)", case.case_ident()))
                    .with_literal(expression(case))
            },
            |case: &EmptyCaseContext| {
                MatchCase::from(format!("Self::{}", case.case_ident())).with_literal(empty(case))
            },
        )
    }

    /// Generates the statement that is the encoded length of the builder.
    ///
    /// # Note
    /// - The length is of the tag and the value of the case.
    /// - The value of a case that is read and written with its levels has the levels left for it.
    /// - The levels left for a value are one less than the variant has.
    fn variant_builder_len(&self, context: &VariantContext) -> MatchStatement {
        let len = |case: &VariantCaseContext| {
            if self.is_nested_field(context, case) {
                format!(
                    "{}::variant_len_nested(value, {})",
                    Self::SUPPORT,
                    Self::LEVELS_BELOW
                )
            } else {
                format!("{}::variant_len(value)", Self::SUPPORT)
            }
        };
        self.variant_builder_match(context, len, |_: &EmptyCaseContext| self.empty_case_len())
    }

    /// Generates the `encode_to_slice_unchecked` function.
    ///
    /// # Note
    /// - The function writes the tag and the value of the case.
    fn variant_builder_encode(&self, context: &VariantContext) -> Function {
        let target: &str = if !context.is_without_cases() {
            "target"
        } else {
            "_target"
        };
        let encode_value = |case: &VariantCaseContext| {
            format!(
                "unsafe {{ {}::encode_variant_unchecked({}, value, target) }}",
                Self::SUPPORT,
                self.tag_number_expression(case.tag_number())
            )
        };
        let encode: MatchStatement =
            self.variant_builder_match(context, encode_value, |case: &EmptyCaseContext| {
                self.empty_case_encode(case)
            });
        self.gen_encode_to_slice_unchecked("builder", target)
            .with_statement(encode)
    }
}
