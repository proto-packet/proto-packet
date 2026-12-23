use crate::rust::PlainStruct;
use crate::{ProjectLayout, ProjectLevels, ServiceClients};
use proto_packet_tree::{QualifiedName, QualifiedNameRef};
use std::collections::{BTreeMap, BTreeSet};

/// What the generator knows about a project.
#[must_use]
#[derive(Clone, Debug)]
pub(crate) struct ProjectContext {
    type_names: BTreeMap<QualifiedName, String>,
    layout: ProjectLayout,
    levels: ProjectLevels,
    copy_types: BTreeSet<QualifiedName>,
    from_types: BTreeSet<QualifiedName>,
    plain_structs: BTreeMap<QualifiedName, PlainStruct>,
    borrowed_builders: BTreeSet<QualifiedName>,
    dependency_types: BTreeSet<QualifiedName>,
    clients: ServiceClients,
}

impl ProjectContext {
    //! Construction

    /// Creates a new [ProjectContext], without clients of services.
    pub(crate) fn new(
        type_names: BTreeMap<QualifiedName, String>,
        layout: ProjectLayout,
        levels: ProjectLevels,
        copy_types: BTreeSet<QualifiedName>,
        from_types: BTreeSet<QualifiedName>,
        plain_structs: BTreeMap<QualifiedName, PlainStruct>,
        borrowed_builders: BTreeSet<QualifiedName>,
    ) -> Self {
        Self {
            type_names,
            layout,
            levels,
            copy_types,
            from_types,
            plain_structs,
            borrowed_builders,
            dependency_types: BTreeSet::default(),
            clients: ServiceClients::default(),
        }
    }

    /// Sets the names of the types of the dependencies. Returns the context itself.
    pub(crate) fn with_dependency_types(mut self, names: BTreeSet<QualifiedName>) -> Self {
        self.dependency_types = names;
        self
    }

    /// Sets the services with a client. Returns the context itself.
    pub(crate) fn with_clients(mut self, clients: ServiceClients) -> Self {
        self.clients = clients;
        self
    }
}

impl ProjectContext {
    //! Properties

    /// Gets the name in Rust of the type with the linked `name`.
    ///
    /// # Note
    /// - The `rust.name` config of the type replaces its name.
    pub(crate) fn type_rust_name<'a>(&'a self, name: QualifiedNameRef<'a>) -> &'a str {
        self.type_names
            .get(name.value())
            .map_or_else(|| name.type_name().value(), String::as_str)
    }

    /// Checks if a dependency declares the type with the `name`, so its code is in another crate.
    pub(crate) fn is_dependency_type(&self, name: QualifiedNameRef<'_>) -> bool {
        self.dependency_types.contains(name.value())
    }

    /// Gets the layout.
    pub(crate) fn layout(&self) -> &ProjectLayout {
        &self.layout
    }

    /// Gets the levels of the types.
    pub(crate) fn levels(&self) -> &ProjectLevels {
        &self.levels
    }

    /// Gets the services with a client.
    pub(crate) const fn clients(&self) -> &ServiceClients {
        &self.clients
    }

    /// Gets the names of the structs and the enums with a `Copy` Rust type.
    pub(crate) fn copy_types(&self) -> &BTreeSet<QualifiedName> {
        &self.copy_types
    }

    /// Checks if the struct or the message with the `name` has a field named `from`.
    pub(crate) fn is_from_type(&self, name: QualifiedNameRef<'_>) -> bool {
        self.from_types.contains(name.value())
    }

    /// Gets the plain struct with the `name`.
    pub(crate) fn plain_struct(&self, name: QualifiedNameRef<'_>) -> Option<PlainStruct> {
        self.plain_structs.get(name.value()).copied()
    }

    /// Checks if the builder of the type with the `name` borrows data, so it has a lifetime.
    pub(crate) fn is_builder_borrowed(&self, name: QualifiedNameRef<'_>) -> bool {
        self.borrowed_builders.contains(name.value())
    }
}
