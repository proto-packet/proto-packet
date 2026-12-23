use crate::jvm::NamedKind;

/// A named type of the project or of a dependency it lists.
#[derive(Clone, Debug)]
pub(crate) struct NamedType {
    /// The package.
    pub(crate) package: String,

    /// The name in the language.
    pub(crate) name: String,

    /// The kind.
    pub(crate) kind: NamedKind,

    /// Whether the type is deprecated.
    pub(crate) is_deprecated: bool,
}

impl NamedType {
    //! Properties

    /// Gets the full name. (ex: `structs.fields.Point`)
    pub(crate) fn full_name(&self) -> String {
        format!("{}.{}", self.package, self.name)
    }
}
