use crate::rust::{
    EmptyCaseContext, Form, RustGenerator, TypeDecContext, TypedField, VariantCaseContext,
    VariantContext,
};
use code_gen::rust::{
    Function, ImplBlock, MatchCase, MatchStatement, WithComments, WithFunctions, WithGenerics,
};
use code_gen::{Block, WithStatements};

impl RustGenerator {
    //! Variant Views

    /// Generates the code of the view form of the variant into the `block`.
    ///
    /// # Note
    /// - The view is like that of a struct or a message.
    /// - It has a getter or a check for each case and a `case` function.
    pub(crate) fn gen_variant_view(&self, context: &VariantContext, block: &mut Block) {
        let checks: Vec<Function> = self.gen_view_case_checks(context);
        self.gen_view(context, checks, block);
        block.add_empty_line();
        block.add_statement(self.gen_variant_view_case(context));
        block.add_empty_line();
        block.add_statement(self.gen_variant_case_enum(context, Form::View));
    }

    /// Generates the checks of the view for the cases without a value.
    ///
    /// # Note
    /// - The check of the native value is called through its type, as the getters are.
    fn gen_view_case_checks(&self, context: &VariantContext) -> Vec<Function> {
        let native: String = self.form_ident(context, Form::Native);
        context
            .empty_cases()
            .iter()
            .map(|case: &EmptyCaseContext| {
                let check: &str = case.check_ident();
                self.gen_case_check(case).with_statement(self.view_match(
                    format!("super::{native}::{check}(native)"),
                    format!("encoded.{check}()"),
                ))
            })
            .collect()
    }

    /// Generates the impl block of the view with the function that gets its case.
    fn gen_variant_view_case(&self, context: &VariantContext) -> ImplBlock {
        let view_case: String = self.variant_case_ident(context.rust_name(), Form::View);
        let views: MatchStatement = MatchStatement::from("*self")
            .with_match_case(
                MatchCase::from(format!("Self::{}(native)", Self::VIEW_NATIVE))
                    .with_statement(self.native_view_cases(context)),
            )
            .with_match_case(
                MatchCase::from(format!("Self::{}(encoded)", Self::VIEW_ENCODED))
                    .with_statement(self.encoded_view_cases(context)),
            );
        let function: Function = self
            .gen_case_function(format!("{view_case}<'a>"))
            .with_statement(views);
        ImplBlock::from(format!("{}<'a>", self.form_ident(context, Form::View)))
            .with_generic("'a")
            .with_comment(" Case")
            .with_function(function)
    }

    /// Generates the match that gets the view case of a `native` variant.
    fn native_view_cases(&self, context: &VariantContext) -> MatchStatement {
        let native: String = self.form_ident(context, Form::Native);
        let view_case: String = self.variant_case_ident(context.rust_name(), Form::View);
        let unrecognized: MatchCase =
            MatchCase::from(format!("super::{native}::{}(unrecognized)", Self::UNRECOGNIZED))
                .with_literal(format!(
                    "{view_case}::{} {{ tag_number: unrecognized.tag_number(), value: unrecognized.value() }}",
                    Self::UNRECOGNIZED
                ));
        self.variant_case_match(
            context,
            "native",
            Some(unrecognized),
            |case: &VariantCaseContext| {
                let (ident, element): (&str, String) = (case.case_ident(), self.case_element(case));
                MatchCase::from(format!("super::{native}::{ident}(value)")).with_literal(format!(
                    "{view_case}::{ident}({element}::element_view(value))"
                ))
            },
            |case: &EmptyCaseContext| {
                let ident: &str = case.case_ident();
                MatchCase::from(format!("super::{native}::{ident}"))
                    .with_literal(format!("{view_case}::{ident}"))
            },
        )
    }

    /// Generates the match that gets the view case of an `encoded` variant, from its ref case.
    fn encoded_view_cases(&self, context: &VariantContext) -> MatchStatement {
        let ref_case: String = self.variant_case_ident(context.rust_name(), Form::Ref);
        let view_case: String = self.variant_case_ident(context.rust_name(), Form::View);
        let unrecognized: MatchCase = MatchCase::from(format!(
            "super::{ref_case}::{} {{ tag_number, value }}",
            Self::UNRECOGNIZED
        ))
        .with_literal(format!(
            "{view_case}::{} {{ tag_number, value }}",
            Self::UNRECOGNIZED
        ));
        self.variant_case_match(
            context,
            "encoded.case()",
            Some(unrecognized),
            |case: &VariantCaseContext| {
                let (ident, element): (&str, String) = (case.case_ident(), self.case_element(case));
                MatchCase::from(format!("super::{ref_case}::{ident}(value)"))
                    .with_literal(format!("{view_case}::{ident}({element}::ref_view(value))"))
            },
            |case: &EmptyCaseContext| {
                let ident: &str = case.case_ident();
                MatchCase::from(format!("super::{ref_case}::{ident}"))
                    .with_literal(format!("{view_case}::{ident}"))
            },
        )
    }

    /// Gets the path of the `Element` impl of the value of the `case`.
    fn case_element(&self, case: &VariantCaseContext) -> String {
        format!("<{} as {}::Element>", case.value_type(), Self::IO)
    }
}
