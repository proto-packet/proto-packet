use crate::SchemaWriter;
use crate::rust::{
    EmptyCaseContext, Form, MemberContext, ProjectContext, RustGenerator, TypeDecContext,
    TypedField, VariantCaseContext, VariantContext,
};
use code_gen::Block;
use proto_packet_tree::{
    QualifiedNameRef, TypeTag, Variant, VariantCase, WithCaseName, WithDeprecated, WithTypeName,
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
    fn gen_variant_form(&self, context: &VariantContext, form: Form) -> Block {
        let mut block: Block = self.gen_variant_lints(context);
        match form {
            Form::Native => self.gen_variant_native(context, &mut block),
            Form::Ref => self.gen_variant_ref(context, &mut block),
            Form::Buf => self.gen_variant_buf(context, &mut block),
            Form::View => self.gen_variant_view(context, &mut block),
            Form::Builder => self.gen_variant_builder(context, &mut block),
            Form::Mut | Form::ViewMut => {}
        }
        block
    }

    /// Generates the start of a file of the variant, which allows the lints its names break.
    ///
    /// # Note
    /// - The cases are linted as camel case, since they are cases of a Rust enum.
    fn gen_variant_lints(&self, context: &VariantContext) -> Block {
        let mut names: Vec<&str> = vec![context.rust_name()];
        names.extend(context.fields().iter().map(TypedField::rust_name));
        names.extend(
            context
                .empty_cases()
                .iter()
                .map(EmptyCaseContext::rust_name),
        );
        self.gen_lints(&names, &[])
    }

    /// Creates the context of the `variant` with the `name`, in the `project_context`.
    fn variant_context(
        &self,
        project_context: &ProjectContext,
        name: QualifiedNameRef<'_>,
        variant: &Variant,
    ) -> VariantContext {
        let mut cases: Vec<VariantCaseContext> = Vec::default();
        let mut empty_cases: Vec<EmptyCaseContext> = Vec::default();
        let mut is_empty_order: Vec<bool> = Vec::default();
        for case in variant.cases() {
            match self.variant_case_context(project_context, case) {
                Some(context) => cases.push(context),
                None => empty_cases.push(self.empty_case_context(case)),
            }
            is_empty_order.push(case.type_tag().is_none());
        }
        VariantContext::new(
            variant.type_name().to_string(),
            Self::LANGUAGE.type_name(variant).to_string(),
            SchemaWriter.variant_text(variant),
            cases,
            empty_cases,
            is_empty_order,
            project_context.levels().named_levels(name),
        )
        .with_builder_borrowed(project_context.is_builder_borrowed(name))
        .with_deprecated(variant.is_deprecated())
    }

    /// Creates the context of the `case`, in the `project_context`, if it has a value.
    ///
    /// # Note
    /// - The getter of a case is `as_` and the snake case of its name. (ex: `as_circle`)
    fn variant_case_context(
        &self,
        project_context: &ProjectContext,
        case: &VariantCase,
    ) -> Option<VariantCaseContext> {
        let type_tag: &TypeTag = case.type_tag()?;
        let name: &str = case.case_name().value();
        let member: MemberContext =
            self.member_context(project_context, case, name, type_tag, case.is_boxed(), true);
        let getter_ident: String = self.case_getter_ident(member.rust_name());
        Some(VariantCaseContext::new(
            member,
            getter_ident,
            case.tag_number().get(),
        ))
    }

    /// Creates the context of the `case` without a value.
    ///
    /// # Note
    /// - The check of a case is `is_` and the snake case of its name. (ex: `is_none`)
    fn empty_case_context(&self, case: &VariantCase) -> EmptyCaseContext {
        let name: &str = case.case_name().value();
        let rust_name: &str = Self::LANGUAGE.case_name(case);
        EmptyCaseContext::new(
            name.to_string(),
            rust_name.to_string(),
            self.ident(rust_name),
            self.case_check_ident(rust_name),
            case.tag_number().get(),
        )
        .with_deprecated(case.is_deprecated())
    }
}
