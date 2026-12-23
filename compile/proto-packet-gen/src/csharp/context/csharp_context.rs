use crate::csharp::Namespaces;
use crate::{ProjectLayout, ServiceClients, StructDependencies};
use proto_packet_tree::{ModPathRef, QualifiedName, QualifiedNameRef};
use std::collections::BTreeMap;

/// What the generator knows about a project.
#[must_use]
#[derive(Clone, Debug)]
pub(crate) struct CSharpContext {
    namespaces: Namespaces,
    type_idents: BTreeMap<QualifiedName, String>,
    layout: ProjectLayout,
    struct_dependencies: StructDependencies,
    clients: ServiceClients,
}

impl CSharpContext {
    //! Construction

    /// Creates a new [CSharpContext].
    ///
    /// # Note
    /// - The `type_idents` map the linked name of each type to its C# identifier.
    pub(crate) const fn new(
        namespaces: Namespaces,
        type_idents: BTreeMap<QualifiedName, String>,
        layout: ProjectLayout,
        struct_dependencies: StructDependencies,
        clients: ServiceClients,
    ) -> Self {
        Self {
            namespaces,
            type_idents,
            layout,
            struct_dependencies,
            clients,
        }
    }
}

impl CSharpContext {
    //! Properties

    /// Gets the layout.
    pub(crate) fn layout(&self) -> &ProjectLayout {
        &self.layout
    }

    /// Gets the types of the dependencies that the layout of each struct depends on.
    pub(crate) const fn struct_dependencies(&self) -> &StructDependencies {
        &self.struct_dependencies
    }

    /// Gets the services with a client.
    pub(crate) const fn clients(&self) -> &ServiceClients {
        &self.clients
    }

    /// Gets the namespace of the schema file with the `mod_path`.
    pub(crate) fn namespace(&self, mod_path: ModPathRef<'_>) -> String {
        self.namespaces.namespace(mod_path)
    }

    /// Gets the C# path of the type with the linked `name`. (ex: `global::App.Shapes.Point`)
    pub(crate) fn type_path(&self, name: QualifiedNameRef<'_>) -> String {
        self.path_beside(name, self.type_ident(name))
    }

    /// Gets the C# identifier of the type with the linked `name`.
    pub(crate) fn type_ident<'a>(&'a self, name: QualifiedNameRef<'a>) -> &'a str {
        self.type_idents
            .get(name.value())
            .map_or_else(|| name.type_name().value(), String::as_str)
    }

    /// Gets the C# path of the type with the C# `ident`, in the namespace of the linked `name`.
    pub(crate) fn path_beside(&self, name: QualifiedNameRef<'_>, ident: &str) -> String {
        match name.mod_path() {
            Some(mod_path) => format!("global::{}.{ident}", self.namespace(mod_path)),
            None => format!("global::{ident}"),
        }
    }

    /// Gets the C# path of the codec of the type with the linked `name`.
    pub(crate) fn codec_path(&self, name: QualifiedNameRef<'_>) -> String {
        format!("{}Codec", self.type_path(name))
    }

    /// Gets the C# path of the view interface of the type with the linked `name`.
    pub(crate) fn view_path(&self, name: QualifiedNameRef<'_>) -> String {
        self.path_beside(name, format!("I{}View", self.type_ident(name)).as_str())
    }
}
