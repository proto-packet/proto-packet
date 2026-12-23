use proto_packet_tree::{ModPath, QualifiedName, TypeName};
use std::fmt::{Display, Formatter};

/// An error linking a project.
#[must_use]
#[derive(Clone, Eq, PartialEq, Hash, Debug)]
pub enum LinkError {
    /// An import names a type that neither the project nor a dependency declares.
    UnresolvedImport {
        /// The mod path of the schema file with the import.
        mod_path: ModPath,

        /// The name of the imported type.
        qualified_name: QualifiedName,
    },

    /// A member names a type or a service that neither the project nor a dependency declares.
    UnresolvedType {
        /// The mod path of the schema file with the member.
        mod_path: ModPath,

        /// The name of the type declaration with the member.
        type_name: TypeName,

        /// The name of the member.
        member_name: String,

        /// The name of the type or the service the member names.
        qualified_name: QualifiedName,
    },

    /// A field, a case or a call names a service as its type.
    ServiceAsType {
        /// The mod path of the schema file with the field, the case or the call.
        mod_path: ModPath,

        /// The name of the type declaration with the field, the case or the call.
        type_name: TypeName,

        /// The name of the field, the case or the call.
        member_name: String,

        /// The name of the service.
        qualified_name: QualifiedName,
    },

    /// A sub-service names a type that isn't a service.
    TypeAsService {
        /// The mod path of the schema file with the sub-service.
        mod_path: ModPath,

        /// The name of the service with the sub-service.
        type_name: TypeName,

        /// The name of the sub-service.
        member_name: String,

        /// The name of the type.
        qualified_name: QualifiedName,
    },

    /// A service is a sub-service of itself through a loop of services.
    ServiceLoop {
        /// The mod path of the schema file with the first service of the loop.
        mod_path: ModPath,

        /// The name of each service of the loop, where each has the next as a sub-service.
        ///
        /// The first service is also the last to make error reporting understandable.
        qualified_names: Vec<QualifiedName>,
    },

    /// A type holds itself through a loop of types without a `box`, so it would have no size.
    TypeLoop {
        /// The mod path of the schema file with the first type of the loop.
        mod_path: ModPath,

        /// The name of each type of the loop, where each holds the next.
        ///
        /// The first type is also the last to make error reporting understandable.
        qualified_names: Vec<QualifiedName>,
    },

    /// A type always holds itself through a loop of types, so a value of it would never end.
    RequiredLoop {
        /// The mod path of the schema file with the first type of the loop.
        mod_path: ModPath,

        /// The name of each type of the loop, where each holds the next.
        ///
        /// The first type is also the last to make error reporting understandable.
        qualified_names: Vec<QualifiedName>,
    },
}

impl LinkError {
    //! Properties

    /// Gets the code.
    pub const fn code(&self) -> &'static str {
        match self {
            Self::UnresolvedImport { .. } => "L_UNRESOLVED_IMPORT",
            Self::UnresolvedType { .. } => "L_UNRESOLVED_TYPE",
            Self::ServiceAsType { .. } => "L_SERVICE_AS_TYPE",
            Self::TypeAsService { .. } => "L_TYPE_AS_SERVICE",
            Self::ServiceLoop { .. } => "L_SERVICE_LOOP",
            Self::TypeLoop { .. } => "L_TYPE_LOOP",
            Self::RequiredLoop { .. } => "L_REQUIRED_LOOP",
        }
    }

    /// Gets the mod path of the schema file with the error.
    pub const fn mod_path(&self) -> &ModPath {
        match self {
            Self::UnresolvedImport { mod_path, .. }
            | Self::UnresolvedType { mod_path, .. }
            | Self::ServiceAsType { mod_path, .. }
            | Self::TypeAsService { mod_path, .. }
            | Self::ServiceLoop { mod_path, .. }
            | Self::TypeLoop { mod_path, .. }
            | Self::RequiredLoop { mod_path, .. } => mod_path,
        }
    }
}

impl LinkError {
    //! Display

    /// Formats the `qualified_names` of a loop. (ex: `` `a.A` -> `b.B` -> `a.A` ``)
    fn fmt_loop(
        &self,
        qualified_names: &[QualifiedName],
        f: &mut Formatter<'_>,
    ) -> std::fmt::Result {
        for (index, qualified_name) in qualified_names.iter().enumerate() {
            if index > 0 {
                f.write_str(" -> ")?;
            }
            write!(f, "`{qualified_name}`")?;
        }
        Ok(())
    }
}

impl std::error::Error for LinkError {}

impl Display for LinkError {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::UnresolvedImport { qualified_name, .. } => {
                write!(f, "unresolved import `{qualified_name}`")
            }
            Self::UnresolvedType {
                type_name,
                member_name,
                qualified_name,
                ..
            } => write!(
                f,
                "unresolved type `{qualified_name}` of `{type_name}.{member_name}`"
            ),
            Self::ServiceAsType {
                type_name,
                member_name,
                qualified_name,
                ..
            } => write!(
                f,
                "the service `{qualified_name}` can't be the type of `{type_name}.{member_name}`"
            ),
            Self::TypeAsService {
                type_name,
                member_name,
                qualified_name,
                ..
            } => write!(
                f,
                "`{type_name}.{member_name}` has no `returns`, but the type `{qualified_name}` isn't a service"
            ),
            Self::ServiceLoop {
                qualified_names, ..
            } => {
                f.write_str("a service is a sub-service of itself: ")?;
                self.fmt_loop(qualified_names, f)
            }
            Self::TypeLoop {
                qualified_names, ..
            } => {
                f.write_str("a type holds itself without a `box`: ")?;
                self.fmt_loop(qualified_names, f)
            }
            Self::RequiredLoop {
                qualified_names, ..
            } => {
                f.write_str("a type always holds itself, so a value of it never ends: ")?;
                self.fmt_loop(qualified_names, f)
            }
        }
    }
}
