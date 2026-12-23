use crate::{FileWarnings, ProjectConfig};
use clerr::{Code, Properties, Report, Severity};
use lex::lexer::Span;
use proto_packet_gen::{GenError, ProjectLevels, StructLayout};
use proto_packet_link::{LinkError, LinkWarning};
use proto_packet_parse::{ParseError, SpanReport};
use proto_packet_tree::{FieldName, ModName, TreeError, TypeName};
use proto_packet_validate::ValidateError;
use std::fmt::{Display, Formatter};
use std::io;
use std::path::{Path, PathBuf};

/// An error compiling a project.
#[must_use]
#[derive(Debug)]
pub enum CompileError {
    /// A folder could not be read.
    ReadFolder {
        /// The path of the folder.
        path: PathBuf,

        /// The cause.
        error: io::Error,
    },

    /// A schema file could not be read.
    ReadSchemaFile {
        /// The path of the schema file.
        path: PathBuf,

        /// The cause.
        error: io::Error,
    },

    /// The source folder has a symbolic link to a folder, and following it could make a loop.
    LinkedFolder {
        /// The path of the link.
        path: PathBuf,
    },

    /// The source folder has no schema files.
    NoSchemaFiles {
        /// The path of the source folder.
        path: PathBuf,
    },

    /// A config file could not be read.
    ReadConfig {
        /// The path of the config file.
        path: PathBuf,

        /// The cause.
        error: io::Error,
    },

    /// A config file is not valid.
    InvalidConfig {
        /// The path of the config file.
        path: PathBuf,

        /// The source of the config file.
        source: String,

        /// The cause, boxed since it is large.
        error: Box<serde_norway::Error>,
    },

    /// A project has more than one config file.
    DuplicateConfig {
        /// The path of the second config file.
        path: PathBuf,
    },

    /// A dependency could not be fetched from its git repository.
    FetchDependency {
        /// The path of the config file that lists the dependency.
        path: PathBuf,

        /// The mod the dependency is mounted on.
        mount: ModName,

        /// The cause. (ex: the error of git)
        message: String,
    },

    /// A dependency isn't fetched yet, and the reader doesn't fetch. (ex: in an editor)
    DependencyNotFetched {
        /// The path of the config file that lists the dependency.
        path: PathBuf,

        /// The mod the dependency is mounted on.
        mount: ModName,

        /// The folder the dependency will be fetched to, if the cache has one.
        folder: Option<PathBuf>,
    },

    /// The folder of a dependency is outside of the git repository it is from.
    DependencyOutsideRepository {
        /// The path of the config file that lists the dependency.
        path: PathBuf,

        /// The mod the dependency is mounted on.
        mount: ModName,
    },

    /// A dependency has no folder.
    MissingDependency {
        /// The path of the config file that lists the dependency.
        path: PathBuf,

        /// The mod the dependency is mounted on.
        mount: ModName,

        /// The path of the folder.
        folder: PathBuf,
    },

    /// A project is in its own dependencies.
    DependencyLoop {
        /// The path of the config file that lists the first project again.
        path: PathBuf,

        /// The root folder of each project of the loop, where each depends on the next.
        ///
        /// The first project is also the last to make error reporting understandable.
        folders: Vec<PathBuf>,
    },

    /// The folder of a dependency holds the project, or is in the project.
    DependencyOverlap {
        /// The path of the config file that lists the dependency.
        path: PathBuf,

        /// The mod the dependency is mounted on.
        mount: ModName,

        /// The path of the folder of the dependency.
        folder: PathBuf,
    },

    /// The path of a schema file is not a mod path.
    InvalidModPath {
        /// The path of the schema file.
        path: PathBuf,

        /// The rule the path breaks.
        message: &'static str,
    },

    /// A schema file could not be parsed.
    Parse {
        /// The path of the schema file.
        path: PathBuf,

        /// The source of the schema file.
        source: String,

        /// The causes, never empty.
        errors: Vec<ParseError>,
    },

    /// A schema file is not valid.
    Validate {
        /// The path of the schema file.
        path: PathBuf,

        /// The source of the schema file.
        source: String,

        /// The causes, never empty.
        errors: Vec<ValidateError>,
    },

    /// The project rejects a schema file or a dependency. (ex: a duplicate mod path)
    Tree {
        /// The path of the schema file, or of the config file that lists the dependency.
        path: PathBuf,

        /// The cause.
        error: TreeError,
    },

    /// The project could not be linked.
    Link {
        /// The path of the schema file with the error.
        path: PathBuf,

        /// The source of the schema file, or an empty string if it can't be read again.
        source: String,

        /// The cause, boxed since it is large.
        error: Box<LinkError>,
    },

    /// The code of the project could not be generated. (ex: two names that conflict in Rust)
    Gen {
        /// The path of the schema file with the error, or of the config file.
        path: PathBuf,

        /// The source of the schema file, or an empty string if it can't be read again.
        source: String,

        /// The cause, boxed since it is large.
        error: Box<GenError>,
    },

    /// The project has warnings, and the warnings are denied.
    Warnings {
        /// The warnings of each schema file with warnings, which are never empty.
        warnings: Vec<FileWarnings>,
    },

    /// A struct is more than `u32::MAX` bytes.
    StructTooLarge {
        /// The path of the schema file with the struct.
        path: PathBuf,

        /// The source of the schema file, or an empty string if it can't be read again.
        source: String,

        /// The name of the struct.
        type_name: TypeName,
    },

    /// A field of a struct that a mut sets in place can be too deep for a writer.
    StructTooDeep {
        /// The path of the schema file with the struct.
        path: PathBuf,

        /// The source of the schema file, or an empty string if it can't be read again.
        source: String,

        /// The name of the struct.
        type_name: TypeName,

        /// The name of the field.
        field_name: FieldName,
    },

    /// An array in a member type exceeds the maximum wire or zero-sized element limit.
    ArrayTooLarge {
        /// The path of the schema file with the type.
        path: PathBuf,

        /// The source of the schema file, or an empty string if it can't be read again.
        source: String,

        /// The name of the type declaration.
        type_name: TypeName,

        /// The name of the field, case, or call.
        member_name: String,
    },

    /// The source folder is in the target folder, so writing the target would lose the source.
    SourceInTarget {
        /// The path of the target folder.
        path: PathBuf,
    },

    /// The target folder has a file the compiler didn't write.
    TargetNotGenerated {
        /// The path of the file.
        path: PathBuf,
    },

    /// A file of the target folder could not be read.
    ReadFile {
        /// The path of the file.
        path: PathBuf,

        /// The cause.
        error: io::Error,
    },

    /// A file or a folder could not be moved.
    Move {
        /// The path of the file or the folder.
        path: PathBuf,

        /// The cause.
        error: io::Error,
    },

    /// A file of the target folder could not be removed.
    RemoveFile {
        /// The path of the file.
        path: PathBuf,

        /// The cause.
        error: io::Error,
    },

    /// A generated file could not be written.
    WriteFile {
        /// The path of the generated file.
        path: PathBuf,

        /// The cause.
        error: io::Error,
    },
}

impl CompileError {
    //! Properties

    /// Gets the code.
    pub fn code(&self) -> &'static str {
        match self {
            Self::ReadFolder { .. } => "C_READ_FOLDER",
            Self::ReadSchemaFile { .. } => "C_READ_SCHEMA_FILE",
            Self::LinkedFolder { .. } => "C_LINKED_FOLDER",
            Self::NoSchemaFiles { .. } => "C_NO_SCHEMA_FILES",
            Self::ReadConfig { .. } => "C_READ_CONFIG",
            Self::InvalidConfig { .. } => "C_INVALID_CONFIG",
            Self::DuplicateConfig { .. } => "C_DUPLICATE_CONFIG",
            Self::FetchDependency { .. } => "C_FETCH_DEPENDENCY",
            Self::DependencyNotFetched { .. } => "C_DEPENDENCY_NOT_FETCHED",
            Self::DependencyOutsideRepository { .. } => "C_DEPENDENCY_OUTSIDE_REPOSITORY",
            Self::MissingDependency { .. } => "C_MISSING_DEPENDENCY",
            Self::DependencyLoop { .. } => "C_DEPENDENCY_LOOP",
            Self::DependencyOverlap { .. } => "C_DEPENDENCY_OVERLAP",
            Self::InvalidModPath { .. } => "C_INVALID_MOD_PATH",
            Self::Parse { errors, .. } => errors
                .first()
                .map_or("C_PARSE", |error: &ParseError| error.reason().code()),
            Self::Validate { errors, .. } => errors
                .first()
                .map_or("C_VALIDATE", |error: &ValidateError| error.reason().code()),
            Self::Tree { .. } => "C_INVALID_PROJECT",
            Self::Link { error, .. } => error.code(),
            Self::Gen { error, .. } => error.code(),
            Self::Warnings { warnings } => self
                .first_warning(warnings)
                .map_or("C_WARNINGS", LinkWarning::code),
            Self::StructTooLarge { .. } => "C_STRUCT_TOO_LARGE",
            Self::StructTooDeep { .. } => "C_STRUCT_TOO_DEEP",
            Self::ArrayTooLarge { .. } => "C_ARRAY_TOO_LARGE",
            Self::SourceInTarget { .. } => "C_SOURCE_IN_TARGET",
            Self::TargetNotGenerated { .. } => "C_TARGET_NOT_GENERATED",
            Self::ReadFile { .. } => "C_READ_FILE",
            Self::Move { .. } => "C_MOVE",
            Self::RemoveFile { .. } => "C_REMOVE_FILE",
            Self::WriteFile { .. } => "C_WRITE_FILE",
        }
    }

    /// Gets the path of the file or the folder with the error.
    pub fn path(&self) -> &Path {
        match self {
            Self::ReadFolder { path, .. }
            | Self::ReadSchemaFile { path, .. }
            | Self::LinkedFolder { path }
            | Self::NoSchemaFiles { path }
            | Self::ReadConfig { path, .. }
            | Self::InvalidConfig { path, .. }
            | Self::DuplicateConfig { path }
            | Self::FetchDependency { path, .. }
            | Self::DependencyNotFetched { path, .. }
            | Self::DependencyOutsideRepository { path, .. }
            | Self::MissingDependency { path, .. }
            | Self::DependencyLoop { path, .. }
            | Self::DependencyOverlap { path, .. }
            | Self::InvalidModPath { path, .. }
            | Self::Parse { path, .. }
            | Self::Validate { path, .. }
            | Self::Tree { path, .. }
            | Self::Link { path, .. }
            | Self::Gen { path, .. }
            | Self::StructTooLarge { path, .. }
            | Self::StructTooDeep { path, .. }
            | Self::ArrayTooLarge { path, .. }
            | Self::SourceInTarget { path }
            | Self::TargetNotGenerated { path }
            | Self::ReadFile { path, .. }
            | Self::Move { path, .. }
            | Self::RemoveFile { path, .. }
            | Self::WriteFile { path, .. } => path.as_path(),
            Self::Warnings { warnings } => {
                warnings.first().map_or(Path::new(""), FileWarnings::path)
            }
        }
    }

    /// Gets the first of the `warnings`.
    fn first_warning<'a>(&self, warnings: &'a [FileWarnings]) -> Option<&'a LinkWarning> {
        warnings
            .iter()
            .find_map(|file: &FileWarnings| file.findings().first())
    }
}

impl CompileError {
    //! Reports

    /// Creates the reports of the error.
    ///
    /// # Note
    /// - A parse or validate error has a report for each cause.
    /// - Denied warnings have a report for each warning, as an error.
    ///
    /// # Panics
    /// Panics if a parse or validate error isn't from its source.
    pub fn reports(&self) -> Vec<Report> {
        match self {
            Self::Parse {
                path,
                source,
                errors,
            } => {
                let file_name: String = path.display().to_string();
                errors
                    .iter()
                    .map(|error: &ParseError| error.report(file_name.as_str(), source.as_str()))
                    .collect()
            }
            Self::Validate {
                path,
                source,
                errors,
            } => {
                let file_name: String = path.display().to_string();
                errors
                    .iter()
                    .map(|error: &ValidateError| error.report(file_name.as_str(), source.as_str()))
                    .collect()
            }
            Self::Warnings { warnings } => warnings
                .iter()
                .flat_map(|file: &FileWarnings| file.reports(Severity::Error))
                .collect(),
            _ => vec![self.report()],
        }
    }

    /// Creates the report of the error.
    ///
    /// # Note
    /// - A parse or validate error reports its first cause, and denied warnings their first
    ///   warning.
    ///
    /// # Panics
    /// Panics if a parse or validate error isn't from its source.
    pub fn report(&self) -> Report {
        match self {
            Self::ReadFolder { path, error }
            | Self::ReadSchemaFile { path, error }
            | Self::ReadConfig { path, error }
            | Self::ReadFile { path, error }
            | Self::Move { path, error }
            | Self::RemoveFile { path, error }
            | Self::WriteFile { path, error } => self.path_report(path, Some(error.to_string())),
            Self::InvalidModPath { path, message } => {
                self.path_report(path, Some(message.to_string()))
            }
            Self::FetchDependency { path, message, .. } => {
                self.path_report(path, Some(message.clone()))
            }
            Self::Parse { path, .. } | Self::Validate { path, .. } => {
                match self.reports().into_iter().next() {
                    Some(report) => report,
                    None => self.path_report(path, None),
                }
            }
            Self::Warnings { .. } => match self.reports().into_iter().next() {
                Some(report) => report,
                None => self.path_report(self.path(), None),
            },
            Self::Tree { path, .. } => self.path_report(path, None),
            Self::InvalidConfig { path, source, .. }
            | Self::Link { path, source, .. }
            | Self::Gen { path, source, .. }
            | Self::StructTooLarge { path, source, .. }
            | Self::StructTooDeep { path, source, .. }
            | Self::ArrayTooLarge { path, source, .. } => {
                self.source_report(path, source, self.span_in(source))
            }
            Self::LinkedFolder { path }
            | Self::NoSchemaFiles { path }
            | Self::DuplicateConfig { path }
            | Self::DependencyNotFetched { path, .. }
            | Self::DependencyOutsideRepository { path, .. }
            | Self::MissingDependency { path, .. }
            | Self::DependencyLoop { path, .. }
            | Self::DependencyOverlap { path, .. }
            | Self::SourceInTarget { path }
            | Self::TargetNotGenerated { path } => self.path_report(path, None),
        }
    }

    /// Finds the span of the error in the `source` of its schema file.
    ///
    /// # Note
    /// - The `source` can be newer than the one of the error. (ex: the text an editor has open)
    /// - An error that isn't of a part of a schema file has no span. (ex: a folder can't be read)
    pub fn span_in(&self, source: &str) -> Option<Span> {
        match self {
            Self::Parse { errors, .. } => errors.first().map(|error: &ParseError| error.span()),
            Self::Validate { errors, .. } => errors.first().map(ValidateError::span),
            Self::InvalidConfig { error, .. } => self.config_file_span(source, error),
            Self::Link { error, .. } => self.link_span(source, error),
            Self::Gen { error, .. } => self.gen_span(source, error),
            Self::StructTooLarge { type_name, .. } => self.struct_span(source, type_name),
            Self::StructTooDeep {
                type_name,
                field_name,
                ..
            } => self.field_span(source, type_name, field_name),
            Self::ArrayTooLarge {
                type_name,
                member_name,
                ..
            } => self.member_span(source, type_name, member_name.as_str()),
            _ => None,
        }
    }

    /// Creates the report of the error at the `span` in the `source` of the file with the `path`.
    ///
    /// # Note
    /// - Without a span the report has the path. (ex: the file changed after it was read)
    fn source_report(&self, path: &Path, source: &str, span: Option<Span>) -> Report {
        match span {
            Some(span) => {
                let file_name: String = path.display().to_string();
                let message: String = self.to_string();
                span.to_report(self.code(), &message, "", &file_name, source)
            }
            None => self.path_report(path, None),
        }
    }

    /// Creates the report of the error with the `path` and the `cause`.
    fn path_report(&self, path: &Path, cause: Option<String>) -> Report {
        let mut properties: Properties =
            Properties::default().with_property("path", path.display().to_string());
        if let Some(cause) = cause {
            properties.add_property("error", cause);
        }
        Report::from(Code::error(self.code(), self.to_string())).with_entry(properties)
    }
}

impl CompileError {
    //! Display

    /// Formats the `folders` of a loop. (ex: `` `a` -> `b` -> `a` ``)
    fn fmt_folders(&self, folders: &[PathBuf], f: &mut Formatter<'_>) -> std::fmt::Result {
        for (index, folder) in folders.iter().enumerate() {
            if index > 0 {
                f.write_str(" -> ")?;
            }
            write!(f, "`{}`", folder.display())?;
        }
        Ok(())
    }
}

impl std::error::Error for CompileError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::ReadFolder { error, .. }
            | Self::ReadSchemaFile { error, .. }
            | Self::ReadConfig { error, .. }
            | Self::ReadFile { error, .. }
            | Self::Move { error, .. }
            | Self::RemoveFile { error, .. }
            | Self::WriteFile { error, .. } => Some(error),
            Self::Tree { error, .. } => Some(error),
            Self::InvalidConfig { error, .. } => Some(&**error),
            _ => None,
        }
    }
}

impl Display for CompileError {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::ReadFolder { .. } => f.write_str("could not read the folder"),
            Self::ReadSchemaFile { .. } => f.write_str("could not read the schema file"),
            Self::LinkedFolder { .. } => {
                f.write_str("the source folder has a symbolic link to a folder")
            }
            Self::NoSchemaFiles { .. } => f.write_str("the source folder has no schema files"),
            Self::ReadConfig { .. } => f.write_str("could not read the config file"),
            Self::InvalidConfig { error, .. } => write!(f, "invalid config: {error}"),
            Self::DuplicateConfig { .. } => write!(
                f,
                "the project has both a `{}` and a `{}`",
                ProjectConfig::FILE_NAMES[0],
                ProjectConfig::FILE_NAMES[1]
            ),
            Self::FetchDependency { mount, .. } => {
                write!(f, "could not fetch the dependency `{mount}`")
            }
            Self::DependencyNotFetched { mount, .. } => write!(
                f,
                "the dependency `{mount}` isn't fetched yet, and `packet check` fetches it"
            ),
            Self::DependencyOutsideRepository { mount, .. } => write!(
                f,
                "the folder of the dependency `{mount}` is outside of its git repository"
            ),
            Self::MissingDependency { mount, folder, .. } => write!(
                f,
                "the dependency `{mount}` has no folder at `{}`",
                folder.display()
            ),
            Self::DependencyLoop { folders, .. } => {
                f.write_str("a project depends on itself: ")?;
                self.fmt_folders(folders, f)
            }
            Self::DependencyOverlap { mount, folder, .. } => write!(
                f,
                "the folder `{}` of the dependency `{mount}` isn't apart from the project",
                folder.display()
            ),
            Self::InvalidModPath { .. } => f.write_str("invalid schema file path"),
            Self::Parse { errors, .. } => match errors.first() {
                Some(error) => Display::fmt(error, f),
                None => f.write_str("could not parse the schema file"),
            },
            Self::Validate { errors, .. } => match errors.first() {
                Some(error) => Display::fmt(error, f),
                None => f.write_str("the schema file is not valid"),
            },
            Self::Tree { error, .. } => Display::fmt(error, f),
            Self::Link { error, .. } => Display::fmt(error, f),
            Self::Gen { error, .. } => Display::fmt(error, f),
            Self::Warnings { warnings } => match self.first_warning(warnings) {
                Some(warning) => Display::fmt(warning, f),
                None => f.write_str("the project has warnings"),
            },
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
            Self::ArrayTooLarge {
                type_name,
                member_name,
                ..
            } => write!(f, "an array in `{type_name}.{member_name}` is too large"),
            Self::SourceInTarget { .. } => f.write_str("the source folder is in the target folder"),
            Self::TargetNotGenerated { .. } => {
                f.write_str("the target folder has a file the compiler didn't write")
            }
            Self::ReadFile { .. } => f.write_str("could not read the file"),
            Self::Move { .. } => f.write_str("could not move the file or the folder"),
            Self::RemoveFile { .. } => f.write_str("could not remove the file"),
            Self::WriteFile { .. } => f.write_str("could not write the generated file"),
        }
    }
}
