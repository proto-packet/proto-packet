use crate::ProjectLayout;
use crate::go::GoNames;
use proto_packet_tree::{
    LinkedProject, ModPath, ModPathRef, QualifiedName, QualifiedNameRef, TypeDec, TypeTag,
    WithTypeName, WithTypeTag,
};
use std::collections::BTreeMap;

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
}

impl<'a> GoContext<'a> {
    //! Construction

    /// Creates the context of the linked `project`, whose target folder has the import `package`.
    pub(crate) fn new(project: &'a LinkedProject, package: &str) -> Self {
        let mut named: BTreeMap<QualifiedName, GoNamed> = BTreeMap::default();
        for (mod_path, schema_file) in project.schema_files() {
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
            named,
        }
    }
}

impl GoContext<'_> {
    //! Properties

    /// Gets the layout of the project.
    pub(crate) fn layout(&self) -> &ProjectLayout {
        &self.layout
    }

    /// Gets the named type with the linked `name`.
    pub(crate) fn named(&self, name: QualifiedNameRef<'_>) -> &GoNamed {
        self.named
            .get(name.value())
            .expect("the project must be linked")
    }

    /// Gets the import path of the package of the `mod_path`.
    pub(crate) fn import_path(&self, mod_path: ModPathRef<'_>) -> String {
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
    /// - An enum is small & a variant is an interface, so neither needs a box.
    /// - An optional value is boxed as its base type.
    pub(crate) fn is_pointer(&self, is_boxed: bool, type_tag: &TypeTag) -> bool {
        let base: &TypeTag = match type_tag {
            TypeTag::Option { base } => base,
            _ => type_tag,
        };
        is_boxed && !self.layout.is_enum(base) && !self.layout.is_variant(base)
    }

    /// Checks if Go can compare values of the `type_tag` by value, so it can be a key of a map.
    ///
    /// # Note
    /// - A list, a map, a message or a variant holds values Go can't compare by value.
    /// - A boxed field is a pointer, which Go compares by its address.
    pub(crate) fn is_comparable(&self, type_tag: &TypeTag) -> bool {
        match type_tag {
            TypeTag::General(_) | TypeTag::Integer(_) | TypeTag::Float(_) | TypeTag::Time(_) => {
                true
            }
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
}
