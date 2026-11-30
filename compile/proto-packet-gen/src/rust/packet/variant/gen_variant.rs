use crate::SchemaWriter;
use crate::rust::{
    Form, ProjectContext, RustGenerator, TypeDecContext, TypedField, VariantCaseContext,
    VariantContext,
};
use code_gen::rust::RustType;
use code_gen::{Block, WithStatements};
use proto_packet_tree::{
    QualifiedNameRef, Variant, VariantCase, WithCaseName, WithTypeName, WithTypeTag,
};

impl RustGenerator {
    //! Variants

    /// Generates the code of each form of the `variant` with the `name`.
    pub(crate) fn gen_variant(
        &self,
        project_context: &ProjectContext,
        name: QualifiedNameRef<'_>,
        variant: &Variant,
    ) -> Vec<(Form, Block)> {
        let context: VariantContext = self.variant_context(project_context, name, variant);
        Form::VARIANT
            .into_iter()
            .map(|form: Form| (form, self.gen_variant_form(&context, form)))
            .collect()
    }

    /// Generates the code of the `form` of the variant.
    ///
    /// # Note
    /// - A variant has no mut, so those forms have no code.
    /// - The view is the same as that of a struct or a message, with a getter for each case.
    fn gen_variant_form(&self, context: &VariantContext, form: Form) -> Block {
        let mut block: Block = self.gen_variant_lints(context);
        match form {
            Form::Native => self.gen_variant_native(context, &mut block),
            Form::Ref => self.gen_variant_ref(context, &mut block),
            Form::Buf => self.gen_variant_buf(context, &mut block),
            Form::View => {
                self.gen_view(context, &mut block);
                block.add_empty_line();
                block.add_statement(self.gen_variant_view_case(context));
                block.add_empty_line();
                block.add_statement(self.gen_variant_case_enum(context, Form::View));
            }
            Form::Builder => self.gen_variant_builder(context, &mut block),
            Form::Mut | Form::ViewMut => {}
        }
        block
    }

    /// Creates the context of the `variant` with the `name`, in the `project_context`.
    ///
    /// # Note
    /// - The getter of a case is `as_` & the snake case of its name. (ex: `as_circle`)
    fn variant_context(
        &self,
        project_context: &ProjectContext,
        name: QualifiedNameRef<'_>,
        variant: &Variant,
    ) -> VariantContext {
        let cases: Vec<VariantCaseContext> = variant
            .cases()
            .iter()
            .map(|case: &VariantCase| {
                let case_name: String = case.case_name().to_string();
                let rust_name: &str = self.rust_name(case, case.case_name().value());
                let rust_type: RustType = self.rust_type(case.type_tag());
                let value_type: String = rust_type.to_string();
                let is_boxed: bool =
                    self.is_field_boxed(project_context, case.is_boxed(), case.type_tag());
                VariantCaseContext::new(
                    case_name,
                    rust_name.to_string(),
                    self.ident(rust_name),
                    self.case_getter_ident(rust_name),
                    case.type_tag().clone(),
                    self.field_kind(project_context, case.type_tag()),
                    project_context.levels().type_levels(case.type_tag()),
                    rust_type.to_option(),
                    value_type,
                    case.tag_number().get(),
                )
                .with_boxed(is_boxed)
                .with_builder_type(self.builder_type(
                    project_context,
                    case.type_tag(),
                    is_boxed,
                ))
            })
            .collect();
        VariantContext::new(
            variant.type_name().to_string(),
            self.rust_name(variant, variant.type_name().value())
                .to_string(),
            SchemaWriter.variant_text(variant),
            cases,
            project_context.levels().named_levels(name),
        )
    }

    /// Generates the start of a file of the variant.
    ///
    /// # Note
    /// - The start allows the lints that the names & the types of the variant break.
    /// - A case is a case of the native enum, so its name is linted as a type name is.
    fn gen_variant_lints(&self, context: &VariantContext) -> Block {
        let cases: &[VariantCaseContext] = context.fields();
        let mut lints: Vec<&str> = Vec::default();
        let is_camel_case: bool = self.is_camel_case(context.rust_name())
            && cases
                .iter()
                .all(|case: &VariantCaseContext| self.is_camel_case(case.rust_name()));
        if !is_camel_case {
            lints.push("non_camel_case_types");
        }
        let mut block: Block = Block::default();
        if !lints.is_empty() {
            block.add_literal(format!("#![allow({})]", lints.join(", ")));
            block.add_empty_line();
        }
        block
    }

    /// Generates the code of the buf form of the variant into the `block`.
    ///
    /// # Note
    /// - A buf has no setters, since a variant with another case is another buf.
    fn gen_variant_buf(&self, context: &VariantContext, block: &mut Block) {
        let buf: String = self.form_ident(context, Form::Buf);

        block.add_statement(self.gen_buf_dec(context));
        block.add_empty_line();
        block.add_statement(self.gen_buf_construction(context));
        block.add_empty_line();
        block.add_statement(self.gen_buf_try_from(context));
        block.add_empty_line();
        block.add_statement(self.gen_buf_eq_native(context));
        block.add_empty_line();
        block.add_statement(self.gen_buf_eq_ref(context));
        block.add_empty_line();
        block.add_statement(self.gen_buf_conversions(context));
        if !context.fields().is_empty() {
            block.add_empty_line();
            block.add_statement(self.gen_variant_buf_cases(context));
        }
        block.add_empty_line();
        block.add_statement(self.gen_encoded_form_encoding(context, buf.as_str()));
        block.add_empty_line();
        block.add_statement(self.gen_buf_decoding(context));
    }
}
