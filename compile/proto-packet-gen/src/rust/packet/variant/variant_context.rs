use crate::TypeLevels;
use crate::rust::{CaseContext, EmptyCaseContext, Form, TypeDecContext, VariantCaseContext};

/// What the generator knows about a variant.
///
/// # Note
/// - The cases with a value are the fields of the variant, and the others are its empty cases.
/// - The declared order of the cases is kept, as whether each case is empty.
#[must_use]
#[derive(Clone, Debug)]
pub(crate) struct VariantContext {
    name: String,
    rust_name: String,
    schema: String,
    cases: Vec<VariantCaseContext>,
    empty_cases: Vec<EmptyCaseContext>,
    is_empty_order: Vec<bool>,
    levels: TypeLevels,
    is_builder_borrowed: bool,
    is_deprecated: bool,
}

impl VariantContext {
    //! Construction

    /// Creates the [VariantContext].
    pub(crate) const fn new(
        name: String,
        rust_name: String,
        schema: String,
        cases: Vec<VariantCaseContext>,
        empty_cases: Vec<EmptyCaseContext>,
        is_empty_order: Vec<bool>,
        levels: TypeLevels,
    ) -> Self {
        Self {
            name,
            rust_name,
            schema,
            cases,
            empty_cases,
            is_empty_order,
            levels,
            is_builder_borrowed: false,
            is_deprecated: false,
        }
    }

    /// Sets if the builder borrows data. Returns the context itself.
    pub(crate) const fn with_builder_borrowed(mut self, is_builder_borrowed: bool) -> Self {
        self.is_builder_borrowed = is_builder_borrowed;
        self
    }

    /// Sets if the type `is_deprecated`. Returns the context itself.
    pub(crate) const fn with_deprecated(mut self, is_deprecated: bool) -> Self {
        self.is_deprecated = is_deprecated;
        self
    }
}

impl VariantContext {
    //! Properties

    /// Gets the declaration of the variant in the schema.
    pub(crate) fn schema(&self) -> &str {
        self.schema.as_str()
    }

    /// Gets the cases without a value.
    pub(crate) fn empty_cases(&self) -> &[EmptyCaseContext] {
        self.empty_cases.as_slice()
    }

    /// Gets the cases, with a value or without one, in the order they are declared.
    pub(crate) fn declared_cases(&self) -> Vec<CaseContext<'_>> {
        let mut cases: std::slice::Iter<'_, VariantCaseContext> = self.cases.iter();
        let mut empty_cases: std::slice::Iter<'_, EmptyCaseContext> = self.empty_cases.iter();
        self.is_empty_order
            .iter()
            .filter_map(|is_empty: &bool| {
                if *is_empty {
                    empty_cases.next().map(CaseContext::Empty)
                } else {
                    cases.next().map(CaseContext::Value)
                }
            })
            .collect()
    }

    /// Checks if the variant has no cases, with a value or without one.
    pub(crate) fn is_without_cases(&self) -> bool {
        self.cases.is_empty() && self.empty_cases.is_empty()
    }
}

impl TypeDecContext for VariantContext {
    type Field = VariantCaseContext;

    fn name(&self) -> &str {
        self.name.as_str()
    }

    fn rust_name(&self) -> &str {
        self.rust_name.as_str()
    }

    fn noun(&self) -> &'static str {
        "variant"
    }

    fn fields_title(&self) -> &'static str {
        "Cases"
    }

    fn forms(&self) -> &'static [Form] {
        &Form::VARIANT
    }

    fn fixed_size(&self) -> Option<usize> {
        None
    }

    fn levels(&self) -> TypeLevels {
        self.levels
    }

    fn fields(&self) -> &[VariantCaseContext] {
        self.cases.as_slice()
    }

    fn is_builder_borrowed(&self) -> bool {
        self.is_builder_borrowed
    }

    fn is_deprecated(&self) -> bool {
        self.is_deprecated
    }

    fn is_member_named(&self, name: &str) -> bool {
        self.field_with_rust_name(name).is_some()
            || self
                .empty_cases
                .iter()
                .any(|case: &EmptyCaseContext| case.rust_name() == name)
    }
}
