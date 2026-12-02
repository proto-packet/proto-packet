use crate::TypeLevels;
use crate::rust::{Form, TypeDecContext, VariantCaseContext};

/// What the generator knows about a variant.
#[must_use]
#[derive(Clone, Debug)]
pub(crate) struct VariantContext {
    name: String,
    rust_name: String,
    schema: String,
    cases: Vec<VariantCaseContext>,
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
        levels: TypeLevels,
    ) -> Self {
        Self {
            name,
            rust_name,
            schema,
            cases,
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
}
