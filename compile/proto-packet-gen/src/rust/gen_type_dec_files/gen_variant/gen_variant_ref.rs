use crate::rust::{Form, RustGenerator, TypeDecContext, VariantCaseContext, VariantContext};
use code_gen::rust::{
    Access, Function, ImplBlock, MatchCase, MatchStatement, Receiver, Signature, WithAccess,
    WithComments, WithFunctions, WithGenerics, WithReceiver, WithResult,
};
use code_gen::{Block, WithStatements};

impl RustGenerator {
    //! Variant Refs

    /// Generates the code of the ref form of the variant into the `block`.
    pub(crate) fn gen_variant_ref(&self, context: &VariantContext, block: &mut Block) {
        let native: String = self.form_ident(context, Form::Native);

        block.add_statement(self.gen_ref_dec(context));
        block.add_empty_line();
        block.add_statement(self.gen_variant_validation(context));
        block.add_empty_line();
        block.add_statement(self.gen_ref_construction(context));
        block.add_empty_line();
        block.add_statement(self.gen_ref_eq_native(context));
        block.add_empty_line();
        block.add_statement(self.gen_ref_eq_buf(context));
        block.add_empty_line();
        block.add_statement(
            self.gen_ref_conversions(context)
                .with_function(self.gen_ref_as_variant()),
        );
        if !context.fields().is_empty() {
            block.add_empty_line();
            block.add_statement(self.gen_variant_ref_cases(context));
        }
        block.add_empty_line();
        block.add_statement(self.gen_variant_ref_case(context));
        block.add_empty_line();
        block.add_statement(self.gen_encoded_form_encoding(context, self.ref_type(context, "'_")));
        block.add_empty_line();
        block.add_statement(self.gen_ref_decoding(
            context,
            format!("unsafe {{ super::{native}::decode_unchecked(self.bytes) }}"),
        ));
        block.add_empty_line();
        block.add_statement(self.gen_variant_case_enum(context, Form::Ref));
    }

    /// Generates the impl block with the validation, which the buf also uses.
    ///
    /// # Note
    /// - The tag is checked first.
    /// - The value of a case the variant has is checked as its type, a level below the variant.
    /// - The value of an unrecognized case isn't checked, since its type isn't known.
    fn gen_variant_validation(&self, context: &VariantContext) -> ImplBlock {
        let mut validate: Function = self.gen_ref_validate(context, false);
        if context.fields().is_empty() {
            validate.add_literal(format!("{}::VariantRef::validate(bytes)", Self::VARIANT));
        } else {
            validate.add_semi(format!(
                "let variant: {0}::VariantRef<'_> = {0}::VariantRef::new(bytes)?",
                Self::VARIANT
            ));
            let mut cases: MatchStatement = MatchStatement::from("variant.tag().get()");
            for case in context.fields() {
                let check: String = if self.is_nested_field(context, case) {
                    format!(
                        "variant.validate_value_nested::<{}>(levels - 1)",
                        case.value_type()
                    )
                } else {
                    format!("variant.validate_value::<{}>()", case.value_type())
                };
                cases.add_match_case(
                    MatchCase::from(case.tag_number().to_string()).with_literal(check),
                );
            }
            cases.add_match_case(MatchCase::from("_").with_literal("Ok(())"));
            validate.add_statement(cases);
        }
        self.gen_ref_validation_block(context, validate)
    }

    /// Generates the conversion of the ref to the encoded variant of the runtime.
    ///
    /// # Note
    /// - The encoded variant has the tag number of its case & the bytes of its value.
    fn gen_ref_as_variant(&self) -> Function {
        let signature: Signature = Signature::from("as_variant")
            .with_receiver(Receiver::Borrowed)
            .with_result(format!("{}::VariantRef<'a>", Self::VARIANT));
        Function::from(signature)
            .with_comment(
                " Gets the encoded variant, which has the tag number of its case & the bytes of its value.",
            )
            .with_access(Access::Public)
            .with_const(true)
            .with_literal(format!(
                "unsafe {{ {}::VariantRef::new_unchecked(self.bytes) }}",
                Self::VARIANT
            ))
    }

    /// Generates the impl block with the getters of the cases.
    ///
    /// # Note
    /// - A getter gives the value when the variant holds its case.
    fn gen_variant_ref_cases(&self, context: &VariantContext) -> ImplBlock {
        let mut cases: ImplBlock = ImplBlock::from(self.ref_type(context, "'a"))
            .with_generic("'a")
            .with_comment(format!(" {}", context.fields_title()));
        for case in context.fields() {
            let case: &VariantCaseContext = case;
            let signature: Signature = Signature::from(self.getter_ident(case))
                .with_receiver(Receiver::Borrowed)
                .with_result(self.field_getter_type(case, Form::Ref, "'a"));
            cases.add_function(
                self.gen_field_getter(case, Form::Ref, signature)
                    .with_literal(format!(
                        "unsafe {{ self.as_variant().read_unchecked::<{}>({}) }}",
                        case.value_type(),
                        case.tag_number()
                    )),
            );
        }
        cases
    }
}
