use crate::jvm::JvmGenerator;
use crate::{GenError, ProjectLayout, StructDependencies};
use proto_packet_tree::{
    LinkedProject, ModPath, QualifiedName, SchemaFile, TypeDec, WithDeprecated, WithTypeName,
};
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

impl NamedKind {
    //! Construction

    /// Gets the kind of the `type_dec`.
    pub(crate) const fn of(type_dec: &TypeDec) -> Self {
        match type_dec {
            TypeDec::Struct(_) => Self::Struct,
            TypeDec::Message(_) => Self::Message,
            TypeDec::Enum(_) => Self::Enum,
            TypeDec::Variant(_) => Self::Variant,
            TypeDec::Service(_) => Self::Service,
        }
    }
}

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

/// What the generated code of a project needs to know of the whole project.
pub(crate) struct JvmContext {
    /// The layout of the project.
    layout: ProjectLayout,

    /// The types of the dependencies that the layout of each struct depends on.
    struct_dependencies: StructDependencies,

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
    ///
    /// # Errors
    /// Returns an error if a dependency has no package. (see [JvmGenerator::dependency_package])
    pub(crate) fn new<G: JvmGenerator>(
        generator: &G,
        project: &LinkedProject,
    ) -> Result<Self, GenError> {
        let mut context: Self = Self {
            layout: ProjectLayout::new(project),
            struct_dependencies: StructDependencies::new(project),
            named: BTreeMap::default(),
            package_types: BTreeMap::default(),
            package_roots: G::PACKAGE_ROOTS
                .iter()
                .map(|root: &&str| root.to_string())
                .collect(),
        };
        for (mod_path, schema_file) in project.schema_files() {
            let package: String = generator.package_name(mod_path.to_ref());
            context.add_schema_file(generator, package, mod_path, schema_file);
        }
        for (mod_path, schema_file) in generator.direct_dependency_files(project) {
            let package: String = generator.dependency_package(project, mod_path)?;
            context.add_schema_file(generator, package, mod_path, schema_file);
        }
        Ok(context)
    }

    /// Adds the types of the `schema_file` with the `mod_path`, whose code is in the `package`.
    fn add_schema_file<G: JvmGenerator>(
        &mut self,
        generator: &G,
        package: String,
        mod_path: &ModPath,
        schema_file: &SchemaFile,
    ) {
        let root: &str = package.split('.').next().unwrap_or_default();
        self.package_roots.insert(root.to_string());
        for type_dec in schema_file.type_decs() {
            self.package_types
                .entry(package.clone())
                .or_default()
                .extend(generator.type_dec_names(type_dec));
            let named_type: NamedType = NamedType {
                package: package.clone(),
                name: generator.type_dec_name(type_dec),
                kind: NamedKind::of(type_dec),
                is_deprecated: type_dec.is_deprecated(),
            };
            self.named.insert(
                QualifiedName::from_parts(mod_path.to_ref(), type_dec.type_name()),
                named_type,
            );
        }
    }
}

impl JvmContext {
    //! Properties

    /// Gets the layout of the project.
    pub(crate) const fn layout(&self) -> &ProjectLayout {
        &self.layout
    }

    /// Gets the types of the dependencies that the layout of each struct depends on.
    pub(crate) const fn struct_dependencies(&self) -> &StructDependencies {
        &self.struct_dependencies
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
