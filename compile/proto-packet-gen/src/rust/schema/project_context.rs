use crate::rust::PlainStruct;
use crate::{ProjectLayout, ProjectLevels};
use proto_packet_tree::{QualifiedName, QualifiedNameRef};
use std::collections::{BTreeMap, BTreeSet};

/// What the generator knows about a project.
#[must_use]
#[derive(Clone, Debug)]
pub(crate) struct ProjectContext {
    layout: ProjectLayout,
    levels: ProjectLevels,
    copy_types: BTreeSet<QualifiedName>,
    from_types: BTreeSet<QualifiedName>,
    plain_structs: BTreeMap<QualifiedName, PlainStruct>,
    borrowed_builders: BTreeSet<QualifiedName>,
}

impl ProjectContext {
    //! Construction

    /// Creates the [ProjectContext].
    pub(crate) const fn new(
        layout: ProjectLayout,
        levels: ProjectLevels,
        copy_types: BTreeSet<QualifiedName>,
        from_types: BTreeSet<QualifiedName>,
        plain_structs: BTreeMap<QualifiedName, PlainStruct>,
        borrowed_builders: BTreeSet<QualifiedName>,
    ) -> Self {
        Self {
            layout,
            levels,
            copy_types,
            from_types,
            plain_structs,
            borrowed_builders,
        }
    }
}

impl ProjectContext {
    //! Properties

    /// Gets the layout.
    pub(crate) fn layout(&self) -> &ProjectLayout {
        &self.layout
    }

    /// Gets the levels of the types.
    pub(crate) fn levels(&self) -> &ProjectLevels {
        &self.levels
    }

    /// Gets the names of the structs & the enums, whose Rust type is `Copy`.
    pub(crate) fn copy_types(&self) -> &BTreeSet<QualifiedName> {
        &self.copy_types
    }

    /// Checks if the struct or the message with the `name` has a field named `from`.
    pub(crate) fn is_from_type(&self, name: QualifiedNameRef<'_>) -> bool {
        self.from_types.contains(name.value())
    }

    /// Gets the plain struct with the `name`, if the struct with the `name` is plain.
    pub(crate) fn plain_struct(&self, name: QualifiedNameRef<'_>) -> Option<PlainStruct> {
        self.plain_structs.get(name.value()).copied()
    }

    /// Checks if the builder of the type with the `name` borrows data, so it has a lifetime.
    pub(crate) fn is_builder_borrowed(&self, name: QualifiedNameRef<'_>) -> bool {
        self.borrowed_builders.contains(name.value())
    }
}
