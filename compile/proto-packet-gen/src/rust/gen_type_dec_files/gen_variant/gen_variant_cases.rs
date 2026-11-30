use crate::rust::{
    Form, RustGenerator, TypeDecContext, TypedField, VariantCaseContext, VariantContext,
};
use code_gen::WithStatements;
use code_gen::rust::{
    Access, Enum, EnumCase, EnumFields, Function, ImplBlock, MatchCase, MatchStatement, Receiver,
    Signature, Var, WithAccess, WithAttributes, WithComments, WithDerives, WithFunctions,
    WithGenerics, WithReceiver, WithResult, WithVarParams,
};

impl RustGenerator {
    //! Variant Cases

    /// Generates the enum of the cases of the `form` of the variant, to match on.
    ///
    /// # Note
    /// - The `form` is the ref or the view.
    /// - A case holds the value its getter in the `form` gives.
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
        for case in context.fields() {
            let view_case: EnumCase = self.view_case(
                format!(" The `{}` case.", case.name()).as_str(),
                case.case_ident(),
                self.field_value_getter_type(case, form, "'a"),
            );
            dec.add_case(view_case);
        }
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
        if context.fields().is_empty() {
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

    /// Generates the function that gets the case of a ref or a view, as the `case` type.
    fn gen_case_function(&self, case: String) -> Function {
        let signature: Signature = Signature::from("case")
            .with_receiver(Receiver::Borrowed)
            .with_result(case);
        Function::from(signature)
            .with_comment(" Gets the case, to match on.")
            .with_attribute("must_use")
            .with_access(Access::Public)
    }

    /// Gets the path of the `Element` impl of the value of the `case`.
    fn case_element(&self, case: &VariantCaseContext) -> String {
        format!("<{} as {}::Element>", case.value_type(), Self::IO)
    }

    /// Generates the impl block of the buf with the setter of each case.
    ///
    /// # Note
    /// - A setter writes the case with the builder of the variant.
    /// - A setter takes the value the builder holds.
    pub(crate) fn gen_variant_buf_cases(&self, context: &VariantContext) -> ImplBlock {
        let builder: String = self.form_ident(context, Form::Builder);
        let mut cases: ImplBlock = ImplBlock::from(self.form_ident(context, Form::Buf))
            .with_comment(format!(" {}", context.fields_title()));
        for case in context.fields() {
            let value_type: String = case
                .builder_type()
                .replace(Self::BUILDER_LIFETIME, "'_")
                .replace("&'_ ", "&");
            let signature: Signature =
                Signature::from(format!("set_{}", self.snake_case(case.rust_name())))
                    .with_receiver(Receiver::BorrowedMut)
                    .with_param(Var::from(("value", value_type.as_str())))
                    .with_result(format!("Result<(), {}>", Self::DECODE_ERROR));
            cases.add_function(
                Function::from(signature)
                    .with_comment(format!(" Sets the `{}` case.", case.name()))
                    .with_comment("")
                    .with_comment(" # Errors")
                    .with_comment(" Returns an error if the case can't be encoded.")
                    .with_access(Access::Public)
                    .with_literal(format!(
                        "{}::set_variant(&mut self.bytes, &super::{builder}::{}(value))",
                        Self::VARIANT,
                        case.case_ident()
                    )),
            );
        }
        cases
    }
}
