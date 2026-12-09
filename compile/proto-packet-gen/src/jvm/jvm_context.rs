use crate::ProjectLayout;
use crate::jvm::JvmGenerator;
use proto_packet_tree::{LinkedProject, QualifiedName, TypeDec, WithDeprecated, WithTypeName};
use std::collections::{BTreeMap, BTreeSet};

/// The kind of a named type.
#[derive(Copy, Clone, Eq, PartialEq, Debug)]
pub(crate) enum NamedKind {
    Struct,
    Message,
    Enum,
    Variant,
    Service,
}

/// A named type of the project.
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

/// What the generated code of a project needs to know of the whole project.
pub(crate) struct JvmContext {
    /// The layout of the project.
    layout: ProjectLayout,

    /// The named types, by their qualified names.
    named: BTreeMap<QualifiedName, NamedType>,

    /// The names of the types of each package, with the class of each service.
    package_types: BTreeMap<String, BTreeSet<String>>,

    /// The first names of the packages.
    ///
    /// # Note
    /// - A local or a member with one of these names would hide the package from a full name.
    package_roots: BTreeSet<String>,
}

impl JvmContext {
    //! Construction

    /// Creates the context of the `project` for the `generator`.
    pub(crate) fn new<G: JvmGenerator>(generator: &G, project: &LinkedProject) -> Self {
        let mut named: BTreeMap<QualifiedName, NamedType> = BTreeMap::default();
        let mut package_types: BTreeMap<String, BTreeSet<String>> = BTreeMap::default();
        let mut package_roots: BTreeSet<String> = G::PACKAGE_ROOTS
            .iter()
            .map(|root: &&str| root.to_string())
            .collect();
        for (mod_path, schema_file) in project.schema_files() {
            let package: String = generator.package_name(mod_path.to_ref());
            package_roots.insert(generator.package_root(mod_path.to_ref()));
            for type_dec in schema_file.type_decs() {
                let name: String = generator.type_dec_name(type_dec);
                package_types
                    .entry(package.clone())
                    .or_default()
                    .extend(generator.type_dec_names(type_dec));
                let qualified: QualifiedName =
                    QualifiedName::from_parts(mod_path.to_ref(), type_dec.type_name());
                let kind: NamedKind = match type_dec {
                    TypeDec::Struct(_) => NamedKind::Struct,
                    TypeDec::Message(_) => NamedKind::Message,
                    TypeDec::Enum(_) => NamedKind::Enum,
                    TypeDec::Variant(_) => NamedKind::Variant,
                    TypeDec::Service(_) => NamedKind::Service,
                };
                let named_type: NamedType = NamedType {
                    package: package.clone(),
                    name,
                    kind,
                    is_deprecated: type_dec.is_deprecated(),
                };
                named.insert(qualified, named_type);
            }
        }
        Self {
            layout: ProjectLayout::new(project),
            named,
            package_types,
            package_roots,
        }
    }
}

impl JvmContext {
    //! Properties

    /// Gets the layout of the project.
    pub(crate) const fn layout(&self) -> &ProjectLayout {
        &self.layout
    }

    /// Gets the named type with the `name`.
    ///
    /// # Panics
    /// A linked project has a type for each name it uses.
    pub(crate) fn named(&self, name: &QualifiedName) -> &NamedType {
        self.named
            .get(name)
            .expect("a linked project has each named type")
    }

    /// Checks if the `package` has a type with the `name`.
    pub(crate) fn has_package_type(&self, package: &str, name: &str) -> bool {
        self.package_types
            .get(package)
            .is_some_and(|names: &BTreeSet<String>| names.contains(name))
    }

    /// Checks if a local or a field with the `name` would hide a package.
    pub(crate) fn is_package_root(&self, name: &str) -> bool {
        self.package_roots.contains(name)
    }
}
