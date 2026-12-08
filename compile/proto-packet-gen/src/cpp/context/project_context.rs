use crate::ProjectLayout;
use proto_packet_tree::{QualifiedName, QualifiedNameRef};
use std::collections::BTreeMap;

/// What the generator knows about a project.
#[must_use]
#[derive(Clone, Debug)]
pub(crate) struct ProjectContext {
    layout: ProjectLayout,
    type_names: BTreeMap<QualifiedName, String>,
    default_cases: BTreeMap<QualifiedName, usize>,
    first_cases: BTreeMap<QualifiedName, String>,
}

impl ProjectContext {
    //! Construction

    /// Creates a new [ProjectContext].
    pub(crate) const fn new(
        layout: ProjectLayout,
        type_names: BTreeMap<QualifiedName, String>,
        default_cases: BTreeMap<QualifiedName, usize>,
        first_cases: BTreeMap<QualifiedName, String>,
    ) -> Self {
        Self {
            layout,
            type_names,
            default_cases,
            first_cases,
        }
    }
}

impl ProjectContext {
    //! Properties

    /// Gets the layout.
    pub(crate) fn layout(&self) -> &ProjectLayout {
        &self.layout
    }

    /// Gets the C++ name of the type with the linked `name`.
    ///
    /// # Note
    /// - The `cpp.name` config of the type replaces its name.
    pub(crate) fn type_cpp_name<'a>(&'a self, name: QualifiedNameRef<'a>) -> &'a str {
        self.type_names
            .get(name.value())
            .map_or_else(|| name.type_name().value(), String::as_str)
    }

    /// Gets the index of the case a default value of the variant with the `name` has.
    ///
    /// Returns `None` when no case has a default value. (ex: a variant without cases)
    pub(crate) fn default_case(&self, name: QualifiedNameRef<'_>) -> Option<usize> {
        self.default_cases.get(name.value()).copied()
    }

    /// Gets the C++ name of the first case of the enum with the `name`, if it has a case.
    pub(crate) fn first_case(&self, name: QualifiedNameRef<'_>) -> Option<&str> {
        self.first_cases.get(name.value()).map(String::as_str)
    }
}
