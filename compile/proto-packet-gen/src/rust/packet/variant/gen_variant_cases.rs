use crate::rust::{
    CaseContext, EmptyCaseContext, Form, RustGenerator, TypeDecContext, TypedField,
    VariantCaseContext, VariantContext,
};
use code_gen::rust::{
    Access, Enum, EnumCase, EnumFields, Function, Receiver, RustType, Signature, Var, WithAccess,
    WithAttributes, WithComments, WithGenerics, WithReceiver, WithResult,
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
            .with_comment(" An unrecognized case, with its tag number and the bytes of its value.")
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
        self.add_type_attributes(
            &mut dec,
            context.is_deprecated(),
            &["Copy", "Clone", "Debug"],
        );
        dec
    }

    /// Generates the function that gets the case of a ref or a view, as the `case_type`.
    pub(crate) fn gen_case_function(&self, case_type: String) -> Function {
        let signature: Signature = Signature::from("case")
            .with_receiver(Receiver::Borrowed)
            .with_result(case_type);
        Function::from(signature)
            .with_comment(" Gets the case, to match on.")
            .with_access(Access::Public)
    }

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
}

impl RustGenerator {
    //! Empty Cases
    //!
    //! # Note
    //! - A case without a value is only its tag, so its value has no bytes.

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
