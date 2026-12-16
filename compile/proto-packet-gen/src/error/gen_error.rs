use crate::{Language, ProjectLevels, StructLayout};
use proto_packet_tree::{
    CallName, CaseName, ConfigName, FieldName, ModPath, QualifiedName, TypeName,
};
use std::fmt::{Display, Formatter};

/// An error generating the code of a linked project.
///
/// # Note
/// - The names of a project can make names that conflict in the generated code.
/// - Each error has the language of its generator.
#[must_use]
#[derive(Clone, Eq, PartialEq, Hash, Debug)]
pub enum GenError {
    /// Two types of a schema file make the same name in the generated code.
    ///
    /// (ex: `Node` & `NodeRef` both make `NodeRef` in Rust)
    TypeNameConflict {
        /// The language.
        language: Language,

        /// The mod path of the schema file with the types.
        mod_path: ModPath,

        /// The name of the first type.
        first: TypeName,

        /// The name of the second type.
        second: TypeName,

        /// The name in the generated code.
        name: String,
    },

    /// A type & a schema file make the same module in the generated code.
    ///
    /// (ex: `struct B` in `a.pps` & the schema file `a/b.pps` in Rust)
    ModNameConflict {
        /// The language.
        language: Language,

        /// The mod path of the schema file with the type.
        mod_path: ModPath,

        /// The name of the type.
        type_name: TypeName,

        /// The mod path of a schema file in the module.
        schema_file: ModPath,

        /// The name of the module in the generated code.
        name: String,
    },

    /// Two schema files make module paths that differ only in ASCII case.
    ModPathConflict {
        /// The language.
        language: Language,

        /// The mod path of the first schema file.
        mod_path: ModPath,

        /// The mod path of the conflicting schema file.
        other: ModPath,
    },

    /// The first module of a schema file has a name the generated code has for another file.
    ///
    /// (ex: `lib` & `lib.x` in Rust)
    ReservedModName {
        /// The language.
        language: Language,

        /// The mod path of the schema file.
        mod_path: ModPath,
    },

    /// A dependency is mounted on a mod with a name the generated code uses. (ex: `std` in Rust)
    ReservedMount {
        /// The language.
        language: Language,

        /// The mod path the dependency is mounted on.
        mount: ModPath,
    },

    /// The project has a dependency, and the generator can't use the code of another project.
    UnsupportedDependency {
        /// The language.
        language: Language,

        /// The mod path the first dependency is mounted on.
        mount: ModPath,
    },

    /// A dependency has no package in the language, so its types can't be named.
    MissingPackage {
        /// The language.
        language: Language,

        /// The mod path the dependency is mounted on.
        mount: ModPath,
    },

    /// A type makes a name that a type of a dependency makes too, in the same package.
    DependencyTypeConflict {
        /// The language.
        language: Language,

        /// The mod path of the schema file with the type.
        mod_path: ModPath,

        /// The name of the type.
        type_name: TypeName,

        /// The qualified name of the type of the dependency.
        dependency_type: QualifiedName,

        /// The full name in the generated code. (ex: `com.example.deck.Card`)
        name: String,
    },

    /// A type has the name of a type the generated code uses without a path. (ex: `Option` in Rust)
    ReservedTypeName {
        /// The language.
        language: Language,

        /// The mod path of the schema file with the type.
        mod_path: ModPath,

        /// The name of the type.
        type_name: TypeName,
    },

    /// A case has a name the generated code has for another case. (ex: `Unrecognized` in Rust)
    ReservedCaseName {
        /// The language.
        language: Language,

        /// The mod path of the schema file with the case.
        mod_path: ModPath,

        /// The name of the enum or the variant.
        type_name: TypeName,

        /// The name of the case.
        case_name: CaseName,
    },

    /// Two fields of a type make the same function in the generated code.
    ///
    /// (ex: `name` & `set_name` both make `set_name` in Rust)
    FieldNameConflict {
        /// The language.
        language: Language,

        /// The mod path of the schema file with the type.
        mod_path: ModPath,

        /// The name of the struct or the message.
        type_name: TypeName,

        /// The name of the first field.
        first: FieldName,

        /// The name of the second field.
        second: FieldName,

        /// The name of the function in the generated code.
        name: String,
    },

    /// Two cases of an enum or a variant make the same case or function in the generated code.
    ///
    /// (ex: `FooBar` & `Foo_Bar` both make `set_foo_bar` in Rust)
    CaseNameConflict {
        /// The language.
        language: Language,

        /// The mod path of the schema file with the enum or the variant.
        mod_path: ModPath,

        /// The name of the enum or the variant.
        type_name: TypeName,

        /// The name of the first case.
        first: CaseName,

        /// The name of the second case.
        second: CaseName,

        /// The name of the case or the function in the generated code.
        name: String,
    },

    /// Two calls of a service make the same function in the generated code.
    ///
    /// (ex: `get` renamed to `find` & `find` both make `find` in Rust)
    CallNameConflict {
        /// The language.
        language: Language,

        /// The mod path of the schema file with the service.
        mod_path: ModPath,

        /// The name of the service.
        type_name: TypeName,

        /// The name of the first call.
        first: CallName,

        /// The name of the second call.
        second: CallName,

        /// The name of the function in the generated code.
        name: String,
    },

    /// Schema files use each other's types in a loop, which the language can't import.
    ///
    /// (ex: `a.pps` uses a type of `b.pps` & `b.pps` a type of `a.pps` in Go)
    ImportLoop {
        /// The language.
        language: Language,

        /// The mod path of the first schema file of the loop.
        mod_path: ModPath,

        /// The mod paths of the schema files of the loop, each importing the next & the last the
        /// first.
        mod_paths: Vec<ModPath>,
    },

    /// A config name of the mod of the language isn't known to its generator. (ex: `rust.unknown`)
    UnknownConfig {
        /// The language.
        language: Language,

        /// The mod path of the schema file with the config.
        mod_path: ModPath,

        /// The name of the type declaration with the config.
        type_name: TypeName,

        /// The name of the field or the case with the config.
        member_name: Option<String>,

        /// The config name.
        config_name: ConfigName,
    },

    /// A config value breaks a rule of the generator.
    ///
    /// (ex: a `rust.name` of a type that starts with a lowercase letter)
    InvalidConfig {
        /// The language.
        language: Language,

        /// The mod path of the schema file with the config.
        mod_path: ModPath,

        /// The name of the type declaration with the config.
        type_name: TypeName,

        /// The name of the field or the case with the config.
        member_name: Option<String>,

        /// The config name.
        config_name: ConfigName,

        /// The rule the value breaks.
        message: &'static str,
    },

    /// A struct is more than `u32::MAX` bytes.
    StructTooLarge {
        /// The language.
        language: Language,

        /// The mod path of the schema file with the struct.
        mod_path: ModPath,

        /// The name of the struct.
        type_name: TypeName,
    },

    /// A field of a struct that a mut sets in place can be too deep for a writer.
    StructTooDeep {
        /// The language.
        language: Language,

        /// The mod path of the schema file with the struct.
        mod_path: ModPath,

        /// The name of the struct.
        type_name: TypeName,

        /// The name of the field.
        field_name: FieldName,
    },
}

impl GenError {
    //! Properties

    /// Gets the code.
    pub const fn code(&self) -> &'static str {
        match self {
            Self::TypeNameConflict { .. } => "G_TYPE_NAME_CONFLICT",
            Self::ModNameConflict { .. } => "G_MOD_NAME_CONFLICT",
            Self::ModPathConflict { .. } => "G_MOD_PATH_CONFLICT",
            Self::ReservedModName { .. } => "G_RESERVED_MOD_NAME",
            Self::ReservedMount { .. } => "G_RESERVED_MOUNT",
            Self::UnsupportedDependency { .. } => "G_UNSUPPORTED_DEPENDENCY",
            Self::MissingPackage { .. } => "G_MISSING_PACKAGE",
            Self::DependencyTypeConflict { .. } => "G_DEPENDENCY_TYPE_CONFLICT",
            Self::ReservedTypeName { .. } => "G_RESERVED_TYPE_NAME",
            Self::ReservedCaseName { .. } => "G_RESERVED_CASE_NAME",
            Self::FieldNameConflict { .. } => "G_FIELD_NAME_CONFLICT",
            Self::CaseNameConflict { .. } => "G_CASE_NAME_CONFLICT",
            Self::CallNameConflict { .. } => "G_CALL_NAME_CONFLICT",
            Self::ImportLoop { .. } => "G_IMPORT_LOOP",
            Self::UnknownConfig { .. } => "G_UNKNOWN_CONFIG",
            Self::InvalidConfig { .. } => "G_INVALID_CONFIG",
            Self::StructTooLarge { .. } => "G_STRUCT_TOO_LARGE",
            Self::StructTooDeep { .. } => "G_STRUCT_TOO_DEEP",
        }
    }

    /// Gets the language of the generator.
    pub const fn language(&self) -> Language {
        match self {
            Self::TypeNameConflict { language, .. }
            | Self::ModNameConflict { language, .. }
            | Self::ModPathConflict { language, .. }
            | Self::ReservedModName { language, .. }
            | Self::ReservedMount { language, .. }
            | Self::UnsupportedDependency { language, .. }
            | Self::MissingPackage { language, .. }
            | Self::DependencyTypeConflict { language, .. }
            | Self::ReservedTypeName { language, .. }
            | Self::ReservedCaseName { language, .. }
            | Self::FieldNameConflict { language, .. }
            | Self::CaseNameConflict { language, .. }
            | Self::CallNameConflict { language, .. }
            | Self::ImportLoop { language, .. }
            | Self::UnknownConfig { language, .. }
            | Self::InvalidConfig { language, .. }
            | Self::StructTooLarge { language, .. }
            | Self::StructTooDeep { language, .. } => *language,
        }
    }

    /// Gets the mod path of the schema file with the error.
    ///
    /// # Note
    /// - An error of a dependency has the mod path it is mounted on.
    pub const fn mod_path(&self) -> &ModPath {
        match self {
            Self::TypeNameConflict { mod_path, .. }
            | Self::ModNameConflict { mod_path, .. }
            | Self::ModPathConflict { mod_path, .. }
            | Self::ReservedModName { mod_path, .. }
            | Self::DependencyTypeConflict { mod_path, .. }
            | Self::ReservedTypeName { mod_path, .. }
            | Self::ReservedCaseName { mod_path, .. }
            | Self::FieldNameConflict { mod_path, .. }
            | Self::CaseNameConflict { mod_path, .. }
            | Self::CallNameConflict { mod_path, .. }
            | Self::ImportLoop { mod_path, .. }
            | Self::UnknownConfig { mod_path, .. }
            | Self::InvalidConfig { mod_path, .. }
            | Self::StructTooLarge { mod_path, .. }
            | Self::StructTooDeep { mod_path, .. } => mod_path,
            Self::ReservedMount { mount, .. }
            | Self::UnsupportedDependency { mount, .. }
            | Self::MissingPackage { mount, .. } => mount,
        }
    }
}

impl std::error::Error for GenError {}

impl Display for GenError {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        let language: Language = self.language();
        match self {
            Self::TypeNameConflict {
                first,
                second,
                name,
                ..
            } => write!(
                f,
                "the types `{first}` & `{second}` both make `{name}` in {language}"
            ),
            Self::ModNameConflict {
                type_name,
                schema_file,
                name,
                ..
            } => write!(
                f,
                "the type `{type_name}` & the schema file `{schema_file}` both make the module `{name}` in {language}"
            ),
            Self::ModPathConflict {
                mod_path, other, ..
            } => write!(
                f,
                "the schema files `{mod_path}` and `{other}` conflict on case-insensitive file systems in {language}"
            ),
            Self::ReservedModName { mod_path, .. } => write!(
                f,
                "the first module of the schema file `{mod_path}` is reserved in {language}"
            ),
            Self::ReservedMount { mount, .. } => write!(
                f,
                "a dependency can't have the mod `{mount}`, which is reserved in {language}"
            ),
            Self::UnsupportedDependency { mount, .. } => write!(
                f,
                "a project with a dependency can't be compiled to {language} yet, \
                 & this one has `{mount}`"
            ),
            Self::MissingPackage { mount, .. } => write!(
                f,
                "the dependency `{mount}` has no {language} package, \
                 so add `{}` to the `packages` of its own config file",
                language.config_mod()
            ),
            Self::DependencyTypeConflict {
                type_name,
                dependency_type,
                name,
                ..
            } => write!(
                f,
                "the type `{type_name}` & the type `{dependency_type}` of a dependency \
                 both make `{name}` in {language}"
            ),
            Self::ReservedTypeName { type_name, .. } => write!(
                f,
                "the name of the type `{type_name}` is reserved in {language}"
            ),
            Self::ReservedCaseName {
                type_name,
                case_name,
                ..
            } => write!(
                f,
                "the name of the case `{case_name}` of `{type_name}` is reserved in {language}"
            ),
            Self::FieldNameConflict {
                type_name,
                first,
                second,
                name,
                ..
            } => write!(
                f,
                "the fields `{first}` & `{second}` of `{type_name}` both make `{name}` in {language}"
            ),
            Self::CaseNameConflict {
                type_name,
                first,
                second,
                name,
                ..
            } => write!(
                f,
                "the cases `{first}` & `{second}` of `{type_name}` both make `{name}` in {language}"
            ),
            Self::CallNameConflict {
                type_name,
                first,
                second,
                name,
                ..
            } => write!(
                f,
                "the calls `{first}` & `{second}` of `{type_name}` both make `{name}` in {language}"
            ),
            Self::ImportLoop { mod_paths, .. } => {
                let names: Vec<String> = mod_paths
                    .iter()
                    .map(|mod_path: &ModPath| format!("`{mod_path}`"))
                    .collect();
                write!(
                    f,
                    "the schema files {} use each other's types in a loop, \
                     which {language} can't import",
                    names.join(" & ")
                )
            }
            Self::UnknownConfig { config_name, .. } => write!(
                f,
                "unknown config `{config_name}` of the {language} generator"
            ),
            Self::InvalidConfig {
                config_name,
                message,
                ..
            } => write!(
                f,
                "invalid config `{config_name}` of the {language} generator: {message}"
            ),
            Self::StructTooLarge { type_name, .. } => write!(
                f,
                "the struct `{type_name}` is more than {} bytes",
                StructLayout::MAX_SIZE
            ),
            Self::StructTooDeep {
                type_name,
                field_name,
                ..
            } => write!(
                f,
                "the field `{type_name}.{field_name}` can be more than {} levels deep",
                ProjectLevels::MAX_NESTED_LEVELS
            ),
        }
    }
}
