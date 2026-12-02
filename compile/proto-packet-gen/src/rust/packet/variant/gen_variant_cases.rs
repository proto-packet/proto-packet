use crate::rust::{
    CaseContext, EmptyCaseContext, Form, RustGenerator, TypeDecContext, TypedField,
    VariantCaseContext, VariantContext,
};
use code_gen::WithStatements;
use code_gen::rust::{
    Access, Enum, EnumCase, EnumFields, Function, ImplBlock, MatchCase, MatchStatement, Receiver,
    RustType, Signature, Var, WithAccess, WithAttributes, WithComments, WithDerives, WithFunctions,
    WithGenerics, WithReceiver, WithResult,
};

impl RustGenerator {
    //! Variant Cases

    /// Generates the enum of the cases of the `form` of the variant, to match on.
    ///
    /// # Note
    /// - The `form` is the ref or the view.
    /// - A case holds the value its getter in the `form` gives.
    /// - A case without a value is a unit case.
    pub(crate) fn gen_variant_case_enum(&self, context: &VariantContext, form: Form) -> Enum {
        let form_ident: String = self.form_ident(context, form);
        let unrecognized: EnumCase = EnumCase::from(Self::UNRECOGNIZED)
            .with_comment(" An unrecognized case, with its tag number & the bytes of its value.")
            .with_fields(EnumFields::Named(vec![
                Var::from(("tag_number", Self::TAG_NUMBER)),
                Var::from(("value", "&'a [u8]")),
            ]));
        let mut dec: Enum = Enum::from(self.variant_case_ident(context.rust_name(), form))
            .with_comment(format!(" A case of a [{form_ident}], to match on."))
            .with_generic("'a")
            .with_case(unrecognized);
        for case in self.gen_enum_cases(context, |case: &VariantCaseContext| {
            self.field_value_getter_type(case, form, "'a")
        }) {
            dec.add_case(case);
        }
        dec.add_attribute("must_use");
        self.add_deprecated(&mut dec, context.is_deprecated());
        for derive in ["Copy", "Clone", "Debug"] {
            dec.add_derive(derive);
        }
        dec.set_access(Access::Public);
        dec
    }

    /// Generates the impl block of the ref with the function that gets its case.
    pub(crate) fn gen_variant_ref_case(&self, context: &VariantContext) -> ImplBlock {
        let case_ident: String = self.variant_case_ident(context.rust_name(), Form::Ref);
        let unrecognized: String = format!(
            "{case_ident}::{} {{ tag_number: variant.tag(), value: variant.value() }}",
            Self::UNRECOGNIZED
        );
        let mut function: Function = self.gen_case_function(format!("{case_ident}<'a>"));
        function.add_semi(format!(
            "let variant: {0}::VariantRef<'a> = self.as_variant()",
            Self::VARIANT
        ));
        if !context.has_cases() {
            function.add_literal(unrecognized);
        } else {
            let mut cases: MatchStatement = MatchStatement::from("variant.tag().get()");
            for case in context.fields() {
                cases.add_match_case(
                    MatchCase::from(case.tag_number().to_string()).with_literal(format!(
                        "{case_ident}::{}(unsafe {{ {}::read_element_unchecked(variant.value()) }})",
                        case.case_ident(),
                        self.case_element(case)
                    )),
                );
            }
            for case in context.empty_cases() {
                cases.add_match_case(
                    MatchCase::from(case.tag_number().to_string())
                        .with_literal(format!("{case_ident}::{}", case.case_ident())),
                );
            }
            cases.add_match_case(MatchCase::from("_").with_literal(unrecognized));
            function.add_statement(cases);
        }
        ImplBlock::from(self.ref_type(context, "'a"))
            .with_generic("'a")
            .with_comment(" Case")
            .with_function(function)
    }

    /// Generates the impl block of the view with the function that gets its case.
    pub(crate) fn gen_variant_view_case(&self, context: &VariantContext) -> ImplBlock {
        let native: String = self.form_ident(context, Form::Native);
        let ref_case: String = self.variant_case_ident(context.rust_name(), Form::Ref);
        let view_case: String = self.variant_case_ident(context.rust_name(), Form::View);

        let mut native_cases: MatchStatement = MatchStatement::from("native").with_match_case(
            MatchCase::from(format!("super::{native}::{}(unrecognized)", Self::UNRECOGNIZED))
                .with_literal(format!(
                    "{view_case}::{} {{ tag_number: unrecognized.tag_number(), value: unrecognized.value() }}",
                    Self::UNRECOGNIZED
                )),
        );
        let mut encoded_cases: MatchStatement = MatchStatement::from("encoded.case()")
            .with_match_case(
                MatchCase::from(format!(
                    "super::{ref_case}::{} {{ tag_number, value }}",
                    Self::UNRECOGNIZED
                ))
                .with_literal(format!(
                    "{view_case}::{} {{ tag_number, value }}",
                    Self::UNRECOGNIZED
                )),
            );
        for case in context.fields() {
            let ident: &str = case.case_ident();
            let element: String = self.case_element(case);
            native_cases.add_match_case(
                MatchCase::from(format!("super::{native}::{ident}(value)")).with_literal(format!(
                    "{view_case}::{ident}({element}::element_view(value))"
                )),
            );
            encoded_cases.add_match_case(
                MatchCase::from(format!("super::{ref_case}::{ident}(value)"))
                    .with_literal(format!("{view_case}::{ident}({element}::ref_view(value))")),
            );
        }
        for case in context.empty_cases() {
            let ident: &str = case.case_ident();
            native_cases.add_match_case(
                MatchCase::from(format!("super::{native}::{ident}"))
                    .with_literal(format!("{view_case}::{ident}")),
            );
            encoded_cases.add_match_case(
                MatchCase::from(format!("super::{ref_case}::{ident}"))
                    .with_literal(format!("{view_case}::{ident}")),
            );
        }
        let views: MatchStatement = MatchStatement::from("*self")
            .with_match_case(
                MatchCase::from(format!("Self::{}(native)", Self::VIEW_NATIVE))
                    .with_statement(native_cases),
            )
            .with_match_case(
                MatchCase::from(format!("Self::{}(encoded)", Self::VIEW_ENCODED))
                    .with_statement(encoded_cases),
            );
        let function: Function = self
            .gen_case_function(format!("{view_case}<'a>"))
            .with_statement(views);
        ImplBlock::from(format!("{}<'a>", self.form_ident(context, Form::View)))
            .with_generic("'a")
            .with_comment(" Case")
            .with_function(function)
    }

    /// Generates the function that gets the case of a ref or a view, as the `case_type`.
    fn gen_case_function(&self, case_type: String) -> Function {
        let signature: Signature = Signature::from("case")
            .with_receiver(Receiver::Borrowed)
            .with_result(case_type);
        Function::from(signature)
            .with_comment(" Gets the case, to match on.")
            .with_access(Access::Public)
    }

    /// Gets the path of the `Element` impl of the value of the `case`.
    fn case_element(&self, case: &VariantCaseContext) -> String {
        format!("<{} as {}::Element>", case.value_type(), Self::IO)
    }
}

impl RustGenerator {
    //! Empty Cases
    //!
    //! # Note
    //! - A case without a value is only its tag, so its value has no bytes.

    /// Generates the cases of an enum of the variant, in the order they are declared.
    ///
    /// # Note
    /// - The `value_type` fn gets the type of what a case with a value holds.
    /// - A case without a value is a unit case.
    pub(crate) fn gen_enum_cases<F, T>(
        &self,
        context: &VariantContext,
        value_type: F,
    ) -> Vec<EnumCase>
    where
        F: Fn(&VariantCaseContext) -> T,
        T: Into<RustType>,
    {
        context
            .declared_cases()
            .into_iter()
            .map(|case: CaseContext<'_>| match case {
                CaseContext::Value(case) => {
                    let enum_case: EnumCase = EnumCase::from(case.case_ident())
                        .with_comment(format!(" The `{}` case.", case.name()))
                        .with_fields(EnumFields::Unnamed(vec![value_type(case).into()]));
                    self.with_deprecated(enum_case, case.is_deprecated())
                }
                CaseContext::Empty(case) => {
                    let enum_case: EnumCase = EnumCase::from(case.case_ident())
                        .with_comment(format!(" The `{}` case.", case.name()));
                    self.with_deprecated(enum_case, case.is_deprecated())
                }
            })
            .collect()
    }

    /// Generates the function that checks for the `case` without a value, without its body.
    pub(crate) fn gen_case_check(&self, case: &EmptyCaseContext) -> Function {
        let signature: Signature = Signature::from(case.check_ident())
            .with_receiver(Receiver::Borrowed)
            .with_result("bool");
        let check: Function = Function::from(signature)
            .with_comment(format!(
                " Checks if the variant is the `{}` case.",
                case.name()
            ))
            .with_attribute("must_use")
            .with_access(Access::Public);
        self.with_deprecated(check, case.is_deprecated())
    }

    /// Generates the checks of the view for the cases without a value.
    ///
    /// # Note
    /// - The check of the native value is called through its type, as the getters are.
    pub(crate) fn gen_view_case_checks(&self, context: &VariantContext) -> Vec<Function> {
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

    /// Gets the expression of the encoded length of a variant with a case without a value.
    pub(crate) fn empty_case_len(&self) -> String {
        format!("{}::variant_bytes_len(0)", Self::SUPPORT)
    }

    /// Gets the expression that encodes the `case` without a value to the `target`.
    pub(crate) fn empty_case_encode(&self, case: &EmptyCaseContext) -> String {
        format!(
            "unsafe {{ {}::encode_variant_bytes_unchecked({}, &[], target) }}",
            Self::SUPPORT,
            self.tag_number_expression(case.tag_number())
        )
    }
}
