use crate::rust::{
    CaseContext, EmptyCaseContext, Form, RustGenerator, TypeDecContext, TypedField,
    VariantCaseContext, VariantContext,
};
use code_gen::rust::{
    Access, Function, ImplBlock, Receiver, Signature, WithAccess, WithAttributes, WithComments,
    WithFunctions, WithGenerics, WithReceiver, WithResult,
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
        if self.has_writers() {
            block.add_empty_line();
            block.add_statement(self.gen_ref_eq_buf(context));
        }
        block.add_empty_line();
        block.add_statement(
            self.gen_ref_conversions(context)
                .with_function(self.gen_ref_as_variant()),
        );
        if !context.is_without_cases() {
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
        block.add_statement(self.gen_encoded_form_source(context, self.ref_type(context, "'_")));
        block.add_empty_line();
        block.add_statement(self.gen_variant_case_enum(context, Form::Ref));
    }

    /// Generates the impl block with the validation, for the buf too.
    ///
    /// # Note
    /// - The tag is checked first.
    /// - The value of a case the variant has is checked as its type, a level below the variant.
    /// - The value of an unrecognized case isn't checked, since its type isn't known.
    /// - The value of a case without a value has no bytes.
    fn gen_variant_validation(&self, context: &VariantContext) -> ImplBlock {
        let mut validate: Function = self.gen_ref_validate(context, false);
        if context.is_without_cases() {
            validate.add_literal(format!("{}::VariantRef::validate(bytes)", Self::VARIANT));
        } else {
            validate.add_semi(format!(
                "let variant: {0}::VariantRef<'_> = {0}::VariantRef::new(bytes)?",
                Self::VARIANT
            ));
            let check = |case: &VariantCaseContext| {
                if self.is_nested_field(context, case) {
                    format!(
                        "variant.validate_value_nested::<{}>({})",
                        case.value_type(),
                        Self::LEVELS_BELOW
                    )
                } else {
                    format!("variant.validate_value::<{}>()", case.value_type())
                }
            };
            let empty = |_: &EmptyCaseContext| "variant.validate_empty_value()".to_string();
            self.add_variant_tag_match(context, &mut validate, check, empty, "Ok(())".to_string());
        }
        self.gen_ref_validation_block(context, validate)
    }

    /// Generates the conversion of the ref to the encoded variant of the runtime.
    ///
    /// # Note
    /// - The encoded variant has the tag number of its case and the bytes of its value.
    fn gen_ref_as_variant(&self) -> Function {
        let signature: Signature = Signature::from("as_variant")
            .with_receiver(Receiver::Borrowed)
            .with_result(format!("{}::VariantRef<'a>", Self::VARIANT));
        Function::from(signature)
            .with_comment(
                " Gets the encoded variant, with the tag number of its case and the bytes of its value.",
            )
            .with_attribute("inline")
            .with_access(Access::Public)
            .with_const(true)
            .with_literal(format!(
                "unsafe {{ {}::VariantRef::new_unchecked(self.bytes) }}",
                Self::VARIANT
            ))
    }

    /// Generates the impl block with the getters and the checks of the cases.
    ///
    /// # Note
    /// - A getter gives the value when the variant holds its case.
    /// - A case without a value has a check, not a getter.
    fn gen_variant_ref_cases(&self, context: &VariantContext) -> ImplBlock {
        let mut cases: ImplBlock = ImplBlock::from(self.ref_type(context, "'a"))
            .with_generic("'a")
            .with_comment(format!(" {}", context.fields_title()));
        for case in context.declared_cases() {
            cases.add_function(match case {
                CaseContext::Value(case) => self.gen_ref_case_getter(case),
                CaseContext::Empty(case) => self.gen_case_check(case).with_literal(format!(
                    "self.as_variant().tag().get() == {}",
                    case.tag_number()
                )),
            });
        }
        cases
    }

    /// Generates the getter of the `case`, which gives its value when the variant holds it.
    fn gen_ref_case_getter(&self, case: &VariantCaseContext) -> Function {
        let signature: Signature = Signature::from(self.getter_ident(case))
            .with_receiver(Receiver::Borrowed)
            .with_result(self.field_getter_type(case, Form::Ref, "'a"));
        self.gen_field_getter(case, Form::Ref, signature)
            .with_literal(format!(
                "unsafe {{ self.as_variant().read_unchecked::<{}>({}) }}",
                case.value_type(),
                case.tag_number()
            ))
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
        let value = |case: &VariantCaseContext| {
            format!(
                "{case_ident}::{}(unsafe {{ variant.read_value_unchecked::<{}>() }})",
                case.case_ident(),
                case.value_type()
            )
        };
        let empty = |case: &EmptyCaseContext| format!("{case_ident}::{}", case.case_ident());
        self.add_variant_tag_match(context, &mut function, value, empty, unrecognized);
        ImplBlock::from(self.ref_type(context, "'a"))
            .with_generic("'a")
            .with_comment(" Case")
            .with_function(function)
    }
}
