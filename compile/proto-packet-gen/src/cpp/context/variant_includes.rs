use proto_packet_tree::QualifiedName;
use std::collections::BTreeSet;

/// The types the declaration header of a variant includes for the initializer of its value.
///
/// # Note
/// - They are the types its cases hold, which the initializer needs to be complete.
/// - A type that leads back to the variant can't be included before it, so it isn't one.
#[must_use]
#[derive(Clone, Eq, PartialEq, Debug, Default)]
pub(crate) struct VariantIncludes {
    types: BTreeSet<QualifiedName>,
    is_complete: bool,
}

impl VariantIncludes {
    //! Construction

    /// Creates the includes of the `types`, which are every type the cases hold if `is_complete`.
    pub(crate) const fn new(types: BTreeSet<QualifiedName>, is_complete: bool) -> Self {
        Self { types, is_complete }
    }
}

impl VariantIncludes {
    //! Properties

    /// Gets the types.
    pub(crate) fn types(&self) -> &BTreeSet<QualifiedName> {
        &self.types
    }

    /// Checks if the types are every type the cases hold, so the initializer can be complete.
    pub(crate) const fn is_complete(&self) -> bool {
        self.is_complete
    }
}
