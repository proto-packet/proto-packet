/// What the generator knows about a case of a variant without a value.
///
/// # Note
/// - A case without a value is a unit case of the native enum. (ex: `Self::None`)
/// - The generated code checks for a case without a value, so its identifier is its check.
#[must_use]
#[derive(Clone, Debug)]
pub(crate) struct EmptyCaseContext {
    name: String,
    rust_name: String,
    case_ident: String,
    check_ident: String,
    tag_number: u16,
    is_deprecated: bool,
}

impl EmptyCaseContext {
    //! Construction

    /// Creates a new [EmptyCaseContext].
    pub(crate) const fn new(
        name: String,
        rust_name: String,
        case_ident: String,
        check_ident: String,
        tag_number: u16,
    ) -> Self {
        Self {
            name,
            rust_name,
            case_ident,
            check_ident,
            tag_number,
            is_deprecated: false,
        }
    }

    /// Sets if the case `is_deprecated`. Returns the context itself.
    pub(crate) const fn with_deprecated(mut self, is_deprecated: bool) -> Self {
        self.is_deprecated = is_deprecated;
        self
    }
}

impl EmptyCaseContext {
    //! Properties

    /// Gets the name in the schema.
    pub(crate) fn name(&self) -> &str {
        self.name.as_str()
    }

    /// Gets the name in Rust, from its `rust.name` config or its name.
    pub(crate) fn rust_name(&self) -> &str {
        self.rust_name.as_str()
    }

    /// Gets the Rust identifier of the case of the native enum.
    pub(crate) fn case_ident(&self) -> &str {
        self.case_ident.as_str()
    }

    /// Gets the Rust identifier of the function that checks for the case. (ex: `is_none`)
    pub(crate) fn check_ident(&self) -> &str {
        self.check_ident.as_str()
    }

    /// Gets the tag number.
    pub(crate) const fn tag_number(&self) -> u16 {
        self.tag_number
    }

    /// Checks if the case is deprecated.
    pub(crate) const fn is_deprecated(&self) -> bool {
        self.is_deprecated
    }
}
