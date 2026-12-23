use proto_packet_tree::{ModPath, QualifiedName, TypeName};
use std::fmt::{Display, Formatter};

/// A warning of a linked project, which doesn't stop the project from being generated.
#[must_use]
#[derive(Clone, Eq, PartialEq, Hash, Debug)]
pub enum LinkWarning {
    /// An import that no type of its schema file names a type by.
    UnusedImport {
        /// The mod path of the schema file with the import.
        mod_path: ModPath,

        /// The name of the imported type.
        qualified_name: QualifiedName,

        /// The local name or alias of the import.
        local_name: TypeName,
    },

    /// A field, a case, a call or a sub-service names a deprecated type.
    ///
    /// # Note
    /// - A deprecated type or member can name a deprecated type, since it goes with it.
    DeprecatedType {
        /// The mod path of the schema file with the field, the case or the call.
        mod_path: ModPath,

        /// The name of the type declaration with the field, the case or the call.
        type_name: TypeName,

        /// The name of the field, the case or the call.
        member_name: String,

        /// The name of the deprecated type.
        qualified_name: QualifiedName,
    },
}

impl LinkWarning {
    //! Properties

    /// Gets the code.
    pub const fn code(&self) -> &'static str {
        match self {
            Self::UnusedImport { .. } => "W_UNUSED_IMPORT",
            Self::DeprecatedType { .. } => "W_DEPRECATED",
        }
    }

    /// Gets the mod path of the schema file with the warning.
    pub const fn mod_path(&self) -> &ModPath {
        match self {
            Self::UnusedImport { mod_path, .. } | Self::DeprecatedType { mod_path, .. } => mod_path,
        }
    }
}

impl Display for LinkWarning {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::UnusedImport { qualified_name, .. } => {
                write!(f, "unused import `{qualified_name}`")
            }
            Self::DeprecatedType {
                type_name,
                member_name,
                qualified_name,
                ..
            } => write!(
                f,
                "`{type_name}.{member_name}` uses the deprecated type `{qualified_name}`"
            ),
        }
    }
}
