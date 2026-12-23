use crate::rust::{
    CaseContext, EmptyCaseContext, RustGenerator, VariantCaseContext, VariantContext,
};
use code_gen::WithStatements;
use code_gen::rust::{Function, MatchCase, MatchStatement};

impl RustGenerator {
    //! Variant Matches

    /// Generates the match on the `scrutinee`, with an arm for each case of the variant.
    ///
    /// # Note
    /// - The `first` arm goes before the cases. (ex: the unrecognized case)
    /// - The `value` fn gives the arm of a case with a value, and the `empty` fn one without.
    /// - The arms are in the declared order of the cases.
    pub(crate) fn variant_case_match<V, E>(
        &self,
        context: &VariantContext,
        scrutinee: &str,
        first: Option<MatchCase>,
        value: V,
        empty: E,
    ) -> MatchStatement
    where
        V: Fn(&VariantCaseContext) -> MatchCase,
        E: Fn(&EmptyCaseContext) -> MatchCase,
    {
        let mut statement: MatchStatement = MatchStatement::from(scrutinee);
        if let Some(first) = first {
            statement.add_match_case(first);
        }
        for case in context.declared_cases() {
            statement.add_match_case(match case {
                CaseContext::Value(case) => value(case),
                CaseContext::Empty(case) => empty(case),
            });
        }
        statement
    }

    /// Generates the match on the native variant, with the `unrecognized` arm first.
    ///
    /// # Note
    /// - The value of a case is bound to the `binding`.
    /// - The `value` fn gives the expression of a case with a value, and the `empty` fn one
    ///   without.
    pub(crate) fn native_case_match<V, E>(
        &self,
        context: &VariantContext,
        unrecognized: MatchCase,
        binding: &str,
        value: V,
        empty: E,
    ) -> MatchStatement
    where
        V: Fn(&VariantCaseContext) -> String,
        E: Fn(&EmptyCaseContext) -> String,
    {
        self.variant_case_match(
            context,
            "self",
            Some(unrecognized),
            |case: &VariantCaseContext| {
                MatchCase::from(self.case_pattern(case, binding)).with_literal(value(case))
            },
            |case: &EmptyCaseContext| {
                MatchCase::from(format!("Self::{}", case.case_ident())).with_literal(empty(case))
            },
        )
    }

    /// Adds the match on the tag number of the encoded `variant` to the `function`.
    ///
    /// # Note
    /// - The `value` fn gives the expression of a case with a value, and the `empty` fn one
    ///   without.
    /// - A tag number the variant doesn't have gets the `fallback` expression.
    /// - A variant without cases has only the `fallback` expression.
    pub(crate) fn add_variant_tag_match<V, E>(
        &self,
        context: &VariantContext,
        function: &mut Function,
        value: V,
        empty: E,
        fallback: String,
    ) where
        V: Fn(&VariantCaseContext) -> String,
        E: Fn(&EmptyCaseContext) -> String,
    {
        if context.is_without_cases() {
            function.add_literal(fallback);
            return;
        }
        let tag = |tag_number: u16| MatchCase::from(tag_number.to_string());
        let cases: MatchStatement = self
            .variant_case_match(
                context,
                "variant.tag().get()",
                None,
                |case: &VariantCaseContext| tag(case.tag_number()).with_literal(value(case)),
                |case: &EmptyCaseContext| tag(case.tag_number()).with_literal(empty(case)),
            )
            .with_match_case(MatchCase::from("_").with_literal(fallback));
        function.add_statement(cases);
    }

    /// Gets the pattern of the unrecognized case with the `binding` of what it holds.
    pub(crate) fn unrecognized_pattern(&self, binding: &str) -> String {
        format!("Self::{}({binding})", Self::UNRECOGNIZED)
    }

    /// Gets the pattern of the `case` with the `binding` of its value.
    pub(crate) fn case_pattern(&self, case: &VariantCaseContext, binding: &str) -> String {
        format!("Self::{}({binding})", case.case_ident())
    }
}
