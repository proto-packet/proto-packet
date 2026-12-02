use crate::SchemaWriter;
use crate::rust::{
    Form, MemberContext, ProjectContext, RustGenerator, VariantCaseContext, VariantContext,
};
use code_gen::{Block, WithStatements};
use proto_packet_tree::{
    QualifiedNameRef, Variant, VariantCase, WithCaseName, WithDeprecated, WithTypeName, WithTypeTag,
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
    /// - The view is the same as that of a struct or a message, with a getter for each case & a `case` function.
    fn gen_variant_form(&self, context: &VariantContext, form: Form) -> Block {
        let mut block: Block = self.gen_case_lints(context);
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
                let member: MemberContext = self.member_context(
                    project_context,
                    case,
                    case.case_name().value(),
                    case.type_tag(),
                    case.is_boxed(),
                    true,
                );
                let getter_ident: String = self.case_getter_ident(member.rust_name());
                VariantCaseContext::new(member, getter_ident, case.tag_number().get())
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
        .with_builder_borrowed(project_context.is_builder_borrowed(name))
        .with_deprecated(variant.is_deprecated())
    }
}
