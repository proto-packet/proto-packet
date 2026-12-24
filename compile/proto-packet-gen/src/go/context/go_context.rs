use crate::go::GoNames;
use crate::{Language, ProjectLayout, ServiceClients, is_byte};
use proto_packet_tree::{
    DependencyFile, FloatType, GeneralType, LinkedProject, ModNameRef, ModPath, ModPathRef,
    QualifiedName, QualifiedNameRef, TypeDec, TypeTag, WithTypeName, WithTypeTag,
};
use std::collections::{BTreeMap, BTreeSet};

/// The kind of a named type.
#[derive(Copy, Clone, Eq, PartialEq, Hash, Debug)]
pub(crate) enum GoKind {
    /// A struct.
    Struct,

    /// A message.
    Message,

    /// An enum.
    Enum,

    /// A variant.
    Variant,

    /// A service, which is an interface that holds no values.
    Service,
}

/// A named type of the project.
#[must_use]
#[derive(Clone, Debug)]
pub(crate) struct GoNamed {
    /// The mod path of the schema file of the type.
    pub(crate) mod_path: ModPath,

    /// The Go name of the type.
    pub(crate) name: String,

    /// The kind of the type.
    pub(crate) kind: GoKind,
}

/// What the Go generator knows about a project.
#[must_use]
#[derive(Debug)]
pub(crate) struct GoContext<'a> {
    project: &'a LinkedProject,
    layout: ProjectLayout,
    package: String,
    named: BTreeMap<QualifiedName, GoNamed>,
    builders: BTreeSet<QualifiedName>,
    clients: ServiceClients,
}

impl<'a> GoContext<'a> {
    //! Construction

    /// Creates the context of the linked `project`, whose target folder has the import `package`.
    pub(crate) fn new(project: &'a LinkedProject, package: &str) -> Self {
        let mut named: BTreeMap<QualifiedName, GoNamed> = BTreeMap::default();
        let direct_deps = project
            .dependency_files()
            .filter(|(_, file): &(&ModPath, &DependencyFile)| file.is_direct())
            .map(|(mod_path, file): (&ModPath, &DependencyFile)| (mod_path, file.schema_file()));
        for (mod_path, schema_file) in project.schema_files().chain(direct_deps) {
            for type_dec in schema_file.type_decs() {
                let kind: GoKind = match type_dec {
                    TypeDec::Struct(_) => GoKind::Struct,
                    TypeDec::Message(_) => GoKind::Message,
                    TypeDec::Enum(_) => GoKind::Enum,
                    TypeDec::Variant(_) => GoKind::Variant,
                    TypeDec::Service(_) => GoKind::Service,
                };
                let name: QualifiedName =
                    QualifiedName::from_parts(mod_path.to_ref(), type_dec.type_name());
                let go_named: GoNamed = GoNamed {
                    mod_path: mod_path.clone(),
                    name: GoNames.type_name(type_dec),
                    kind,
                };
                named.insert(name, go_named);
            }
        }
        Self {
            project,
            layout: ProjectLayout::new(project),
            package: package.trim_end_matches('/').to_string(),
            builders: Self::builders(project),
            clients: ServiceClients::new(project),
            named,
        }
    }

    /// Gets the names of the types of the `project` and its dependencies that have builders.
    ///
    /// # Note
    /// - A type has one when a member's builder isn't its Go type, until no more types do.
    fn builders(project: &LinkedProject) -> BTreeSet<QualifiedName> {
        let mut builders: BTreeSet<QualifiedName> = BTreeSet::default();
        let all_types: Vec<(QualifiedName, &TypeDec)> = project.all_type_decs().collect();
        loop {
            let mut changed: bool = false;
            for (name, type_dec) in &all_types {
                let members: Vec<&TypeTag> = match type_dec {
                    TypeDec::Struct(structure) => structure
                        .fields()
                        .iter()
                        .map(|field| field.type_tag())
                        .collect(),
                    TypeDec::Message(message) => message
                        .fields()
                        .iter()
                        .map(|field| field.type_tag())
                        .collect(),
                    TypeDec::Variant(variant) => variant
                        .cases()
                        .iter()
                        .filter_map(|case| case.type_tag())
                        .collect(),
                    TypeDec::Enum(_) | TypeDec::Service(_) => Vec::default(),
                };
                if !builders.contains(name)
                    && members
                        .into_iter()
                        .any(|type_tag: &TypeTag| Self::is_built_in(&builders, type_tag))
                {
                    builders.insert(name.clone());
                    changed = true;
                }
            }
            if !changed {
                return builders;
            }
        }
    }

    /// Checks if a value of the `type_tag` has a builder that isn't its Go type, when the
    /// `builders` are the named types with builders.
    ///
    /// # Note
    /// - A list that isn't of bytes, a set or a map is built from elements got by index.
    fn is_built_in(builders: &BTreeSet<QualifiedName>, type_tag: &TypeTag) -> bool {
        match type_tag {
            TypeTag::List { base } => !is_byte(base),
            TypeTag::Set { .. } | TypeTag::Map { .. } => true,
            TypeTag::Array { base, .. } | TypeTag::Option { base } => {
                Self::is_built_in(builders, base)
            }
            TypeTag::Named(name) => builders.contains(name.to_ref().value()),
            _ => false,
        }
    }
}

impl GoContext<'_> {
    //! Properties

    /// Gets the layout of the project.
    pub(crate) fn layout(&self) -> &ProjectLayout {
        &self.layout
    }

    /// Gets the services with a client.
    pub(crate) const fn clients(&self) -> &ServiceClients {
        &self.clients
    }

    /// Gets the named type with the linked `name`.
    pub(crate) fn named(&self, name: QualifiedNameRef<'_>) -> &GoNamed {
        self.named
            .get(name.value())
            .expect("the project must be linked")
    }

    /// Checks if the type with the `name` is declared by a dependency.
    pub(crate) fn is_dependency(&self, name: QualifiedNameRef<'_>) -> bool {
        self.project.type_mount(name).is_some()
    }

    /// Gets the import path of the package of the `mod_path`.
    pub(crate) fn import_path(&self, mod_path: ModPathRef<'_>) -> String {
        if self
            .project
            .dependency_file_with_mod_path(mod_path.value())
            .is_some()
        {
            let mut mod_names = mod_path.mod_names();
            let mount: ModNameRef<'_> = mod_names
                .next()
                .expect("the schema file of a dependency is in the mod it is mounted on");
            let root: &str = self
                .project
                .mount_package(mount, Language::Go.config_mod())
                .expect("checked in check_names")
                .trim_end_matches('/');
            let folders: String = mod_names
                .map(|name: ModNameRef<'_>| GoNames.package_name(name))
                .collect::<Vec<String>>()
                .join("/");
            return format!("{root}/{folders}");
        }
        let folders: String = GoNames.package_folders(mod_path).join("/");
        if self.package.is_empty() {
            folders
        } else {
            format!("{}/{folders}", self.package)
        }
    }
}

impl GoContext<'_> {
    //! Kinds

    /// Gets the kind of the `type_tag`, when it is a named type.
    pub(crate) fn kind(&self, type_tag: &TypeTag) -> Option<GoKind> {
        match type_tag {
            TypeTag::Named(name) => Some(self.named(name.to_ref()).kind),
            _ => None,
        }
    }

    /// Checks if a member of the `type_tag` that the schema boxes is a pointer in Go.
    ///
    /// # Note
    /// - An enum is small and a variant is an interface, so neither needs a box.
    /// - An optional value is boxed as its base type.
    pub(crate) fn is_pointer(&self, is_boxed: bool, type_tag: &TypeTag) -> bool {
        let base: &TypeTag = match type_tag {
            TypeTag::Option { base } => base,
            _ => type_tag,
        };
        is_boxed && !self.layout.is_enum(base) && !self.layout.is_variant(base)
    }

    /// Checks if a value of the `type_tag` has a builder that isn't its Go type.
    pub(crate) fn is_built(&self, type_tag: &TypeTag) -> bool {
        Self::is_built_in(&self.builders, type_tag)
    }

    /// Checks if Go can compare values of the `type_tag` by value, so it can be a key of a map.
    ///
    /// # Note
    /// - A list, a map, a message or a variant holds values Go can't compare by value.
    /// - A boxed field and a `bigint` are pointers, which Go compares by their addresses.
    pub(crate) fn is_comparable(&self, type_tag: &TypeTag) -> bool {
        match type_tag {
            TypeTag::General(GeneralType::BigInt) => false,
            TypeTag::General(_)
            | TypeTag::Integer(_)
            | TypeTag::Float(_)
            | TypeTag::Fixed(_)
            | TypeTag::Probability(_)
            | TypeTag::Time(_) => true,
            TypeTag::List { .. } | TypeTag::Set { .. } | TypeTag::Map { .. } => false,
            TypeTag::Array { base, .. } | TypeTag::Option { base } => self.is_comparable(base),
            TypeTag::Named(name) => match self.project.type_dec_with_name(name.to_ref()) {
                Some(TypeDec::Enum(_)) => true,
                Some(TypeDec::Struct(structure)) => structure.fields().iter().all(|field| {
                    !self.is_pointer(field.is_boxed(), field.type_tag())
                        && self.is_comparable(field.type_tag())
                }),
                _ => false,
            },
        }
    }

    /// Checks if a key of the `type_tag`, which Go can compare by value, can hold a Go NaN.
    ///
    /// # Note
    /// - Go never finds a NaN key in a map, so the map can have it twice.
    pub(crate) fn has_nan(&self, type_tag: &TypeTag) -> bool {
        match type_tag {
            TypeTag::Float(FloatType::Float32 | FloatType::Float64) => true,
            TypeTag::Array { base, .. } | TypeTag::Option { base } => self.has_nan(base),
            TypeTag::Named(name) => match self.project.type_dec_with_name(name.to_ref()) {
                Some(TypeDec::Struct(structure)) => structure
                    .fields()
                    .iter()
                    .any(|field| self.has_nan(field.type_tag())),
                _ => false,
            },
            _ => false,
        }
    }
}
