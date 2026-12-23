use crate::cpp::{Deprecated, VariantIncludes};
use crate::{ProjectLayout, ProjectLevels, ServiceClients};
use proto_packet_tree::{ModPathRef, QualifiedName, QualifiedNameRef, TypeTag};
use std::collections::{BTreeMap, BTreeSet};

/// What the generator knows about a project.
#[must_use]
#[derive(Clone, Debug)]
pub(crate) struct ProjectContext {
    layout: ProjectLayout,
    levels: ProjectLevels,
    type_names: BTreeMap<QualifiedName, String>,
    default_cases: BTreeMap<QualifiedName, usize>,
    variant_includes: BTreeMap<QualifiedName, VariantIncludes>,
    first_cases: BTreeMap<QualifiedName, String>,
    self_built: BTreeSet<QualifiedName>,
    clients: ServiceClients,
    dependency_packages: BTreeMap<String, String>,
    deprecated: Deprecated,
}

impl ProjectContext {
    //! Construction

    /// Creates a new [ProjectContext], without deprecated types and clients of services.
    pub(crate) fn new(
        layout: ProjectLayout,
        levels: ProjectLevels,
        type_names: BTreeMap<QualifiedName, String>,
        default_cases: BTreeMap<QualifiedName, usize>,
        variant_includes: BTreeMap<QualifiedName, VariantIncludes>,
        first_cases: BTreeMap<QualifiedName, String>,
        self_built: BTreeSet<QualifiedName>,
    ) -> Self {
        Self {
            layout,
            levels,
            type_names,
            default_cases,
            variant_includes,
            first_cases,
            self_built,
            clients: ServiceClients::default(),
            dependency_packages: BTreeMap::default(),
            deprecated: Deprecated::default(),
        }
    }
}

impl ProjectContext {
    //! Builder

    /// Sets the `dependency_packages`, mapping each direct mount name to its C++ root namespace.
    pub(crate) fn with_dependency_packages(
        mut self,
        dependency_packages: BTreeMap<String, String>,
    ) -> Self {
        self.dependency_packages = dependency_packages;
        self
    }

    /// Sets the services with a client. Returns the context itself.
    pub(crate) fn with_clients(mut self, clients: ServiceClients) -> Self {
        self.clients = clients;
        self
    }

    /// Sets the `deprecated` types. Returns the context itself.
    pub(crate) fn with_deprecated(mut self, deprecated: Deprecated) -> Self {
        self.deprecated = deprecated;
        self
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

    /// Gets the services with a client.
    pub(crate) const fn clients(&self) -> &ServiceClients {
        &self.clients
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

    /// Gets the types the declaration header of the variant with the `name` includes.
    pub(crate) fn variant_includes(&self, name: QualifiedNameRef<'_>) -> Option<&VariantIncludes> {
        self.variant_includes.get(name.value())
    }

    /// Gets the C++ name of the first case of the enum with the `name`, if it has a case.
    pub(crate) fn first_case(&self, name: QualifiedNameRef<'_>) -> Option<&str> {
        self.first_cases.get(name.value()).map(String::as_str)
    }

    /// Checks if the type with the `name` is its own builder.
    ///
    /// # Note
    /// - A plain struct holds only numbers, enums and other such types. (see `self_built_types`)
    /// - A variant without cases can only be a case it doesn't know.
    pub(crate) fn is_self_built(&self, name: QualifiedNameRef<'_>) -> bool {
        self.self_built.contains(name.value())
    }

    /// Checks if the `type_tag` is a type that is its own builder. (see [Self::is_self_built])
    pub(crate) fn is_self_built_type(&self, type_tag: &TypeTag) -> bool {
        matches!(type_tag, TypeTag::Named(name) if self.is_self_built(name.to_ref()))
    }

    /// Checks if the type with the `name` is deprecated.
    pub(crate) fn is_deprecated(&self, name: QualifiedNameRef<'_>) -> bool {
        self.deprecated.types.contains(name.value())
    }

    /// Checks if the code of the type with the `name` uses a deprecated element.
    pub(crate) fn uses_deprecated(&self, name: QualifiedNameRef<'_>) -> bool {
        self.deprecated.users.contains(name.value())
    }

    /// Gets the C++ root namespace of the direct dependency that owns `mod_path`, if any.
    pub(crate) fn dependency_package(&self, mod_path: ModPathRef<'_>) -> Option<&str> {
        let first: &str = mod_path.mod_names().next()?.value();
        self.dependency_packages.get(first).map(String::as_str)
    }

    /// Checks if the type with the `name` is declared by a direct dependency.
    pub(crate) fn is_dependency(&self, name: QualifiedNameRef<'_>) -> bool {
        name.mod_path()
            .is_some_and(|mod_path: ModPathRef<'_>| self.dependency_package(mod_path).is_some())
    }
}
