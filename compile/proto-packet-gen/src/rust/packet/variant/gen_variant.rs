use crate::SchemaWriter;
use crate::rust::{
    EmptyCaseContext, Form, MemberContext, ProjectContext, RustGenerator, TypeDecContext,
    TypedField, VariantCaseContext, VariantContext,
};
use code_gen::rust::Function;
use code_gen::{Block, WithStatements};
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
    /// - The view is the same as that of a struct or a message, with a getter for each case & a `case` function.
    fn gen_variant_form(&self, context: &VariantContext, form: Form) -> Block {
        let mut block: Block = self.gen_variant_lints(context);
        match form {
            Form::Native => self.gen_variant_native(context, &mut block),
            Form::Ref => self.gen_variant_ref(context, &mut block),
            Form::Buf => self.gen_variant_buf(context, &mut block),
            Form::View => {
                let checks: Vec<Function> = self.gen_view_case_checks(context);
                self.gen_view(context, checks, &mut block);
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
        let cases: Vec<VariantCaseContext> = variant
            .cases()
            .iter()
            .filter_map(|case: &VariantCase| self.variant_case_context(project_context, case))
            .collect();
        let empty_cases: Vec<EmptyCaseContext> = variant
            .cases()
            .iter()
            .filter(|case: &&VariantCase| case.type_tag().is_none())
            .map(|case: &VariantCase| self.empty_case_context(case))
            .collect();
        let is_empty_order: Vec<bool> = variant
            .cases()
            .iter()
            .map(|case: &VariantCase| case.type_tag().is_none())
            .collect();
        VariantContext::new(
            variant.type_name().to_string(),
            self.rust_name(variant, variant.type_name().value())
                .to_string(),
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
    /// - The getter of a case is `as_` & the snake case of its name. (ex: `as_circle`)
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
    /// - The check of a case is `is_` & the snake case of its name. (ex: `is_none`)
    fn empty_case_context(&self, case: &VariantCase) -> EmptyCaseContext {
        let name: &str = case.case_name().value();
        let rust_name: &str = self.rust_name(case, name);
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
