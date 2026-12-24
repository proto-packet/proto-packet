use clerr::{Code, Properties, Report};
use proto_packet_codec::CodecError;
use proto_packet_gen::Language;
use std::fmt::{Display, Formatter};
use std::io;
use std::path::PathBuf;

/// An error running a command.
#[must_use]
#[derive(Debug)]
pub enum CliError {
    /// A schema file could not be read.
    ReadSchemaFile {
        /// The path of the schema file.
        path: PathBuf,

        /// The cause.
        error: io::Error,
    },

    /// A temporary folder could not be created.
    CreateTempFolder {
        /// The path of the folder it is in.
        path: PathBuf,

        /// The cause.
        error: io::Error,
    },

    /// A schema file could not be written. (ex: to a temporary folder)
    WriteSchemaFile {
        /// The path of the schema file.
        path: PathBuf,

        /// The cause.
        error: io::Error,
    },

    /// A schema file isn't formatted.
    NotFormatted {
        /// The path of the schema file.
        path: PathBuf,
    },

    /// The output could not be written.
    WriteOutput {
        /// The cause.
        error: io::Error,
    },

    /// A path could not be found.
    FindPath {
        /// The path.
        path: PathBuf,

        /// The cause.
        error: io::Error,
    },

    /// The schema file is not part of the project in the root folder.
    FileNotInProject {
        /// The path of the schema file.
        path: PathBuf,

        /// The path of the root folder.
        root: PathBuf,
    },

    /// A git command failed. (ex: the ref doesn't exist)
    Git {
        /// The arguments of the command.
        command: String,

        /// The error it wrote.
        message: String,
    },

    /// An option of a command isn't used by the generator of its language. (ex: `--serde`)
    UnusedOption {
        /// The language.
        language: Language,

        /// The name of the option, without its dashes.
        option: &'static str,
    },

    /// An option of a command is needed by the generator of its language. (ex: `--package`)
    MissingOption {
        /// The language.
        language: Language,

        /// The name of the option, without its dashes.
        option: &'static str,
    },

    /// An option of a command has a value the generator of its language can't use.
    ///
    /// (ex: a `--package` of C++ that isn't a namespace)
    InvalidOption {
        /// The language.
        language: Language,

        /// The name of the option, without its dashes.
        option: &'static str,

        /// The value.
        value: String,

        /// The rule the value breaks.
        message: &'static str,
    },

    /// A value could not be read.
    ReadValue {
        /// The path of its file, or `None` for the standard input.
        path: Option<PathBuf>,

        /// The cause.
        error: io::Error,
    },

    /// The type of a value isn't a type of the project.
    InvalidType {
        /// The text of the type.
        type_text: String,

        /// The cause.
        error: CodecError,
    },

    /// A value could not be decoded.
    DecodeValue {
        /// The text of its type.
        type_text: String,

        /// The cause.
        error: CodecError,
    },

    /// A value could not be encoded.
    EncodeValue {
        /// The text of its type.
        type_text: String,

        /// The cause.
        error: CodecError,
    },
}

impl CliError {
    //! Properties

    /// Gets the code.
    pub const fn code(&self) -> &'static str {
        match self {
            Self::ReadSchemaFile { .. } => "CLI_READ_SCHEMA_FILE",
            Self::CreateTempFolder { .. } => "CLI_CREATE_TEMP_FOLDER",
            Self::WriteSchemaFile { .. } => "CLI_WRITE_SCHEMA_FILE",
            Self::NotFormatted { .. } => "CLI_NOT_FORMATTED",
            Self::WriteOutput { .. } => "CLI_WRITE_OUTPUT",
            Self::FindPath { .. } => "CLI_FIND_PATH",
            Self::FileNotInProject { .. } => "CLI_FILE_NOT_IN_PROJECT",
            Self::Git { .. } => "CLI_GIT",
            Self::UnusedOption { .. } => "CLI_UNUSED_OPTION",
            Self::MissingOption { .. } => "CLI_MISSING_OPTION",
            Self::InvalidOption { .. } => "CLI_INVALID_OPTION",
            Self::ReadValue { .. } => "CLI_READ_VALUE",
            Self::InvalidType { .. } => "CLI_INVALID_TYPE",
            Self::DecodeValue { .. } => "CLI_DECODE_VALUE",
            Self::EncodeValue { .. } => "CLI_ENCODE_VALUE",
        }
    }
}

impl CliError {
    //! Report

    /// Creates the report of the error.
    pub fn report(&self) -> Report {
        let mut properties: Properties = Properties::default();
        match self {
            Self::ReadSchemaFile { path, error }
            | Self::CreateTempFolder { path, error }
            | Self::WriteSchemaFile { path, error }
            | Self::FindPath { path, error } => {
                properties.add_property("path", path.display().to_string());
                properties.add_property("error", error.to_string());
            }
            Self::WriteOutput { error } => {
                properties.add_property("error", error.to_string());
            }
            Self::NotFormatted { path } => {
                properties.add_property("path", path.display().to_string());
            }
            Self::FileNotInProject { path, root } => {
                properties.add_property("path", path.display().to_string());
                properties.add_property("root", root.display().to_string());
            }
            Self::Git { command, message } => {
                properties.add_property("command", format!("git {command}"));
                properties.add_property("error", message.as_str());
            }
            Self::UnusedOption { language, option } | Self::MissingOption { language, option } => {
                properties.add_property("language", language.to_string());
                properties.add_property("option", format!("--{option}"));
            }
            Self::InvalidOption {
                language,
                option,
                value,
                ..
            } => {
                properties.add_property("language", language.to_string());
                properties.add_property("option", format!("--{option}"));
                properties.add_property("value", value.as_str());
            }
            Self::ReadValue { path, error } => {
                if let Some(path) = path {
                    properties.add_property("path", path.display().to_string());
                }
                properties.add_property("error", error.to_string());
            }
            Self::InvalidType { type_text, error } => {
                properties.add_property("type", type_text.as_str());
                properties.add_property("error", error.message());
            }
            Self::DecodeValue { type_text, error } | Self::EncodeValue { type_text, error } => {
                properties.add_property("type", type_text.as_str());
                if !error.place().is_empty() {
                    properties.add_property("place", error.place());
                }
                properties.add_property("error", error.message());
            }
        }
        Report::from(Code::error(self.code(), self.to_string())).with_entry(properties)
    }
}

impl std::error::Error for CliError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::ReadSchemaFile { error, .. }
            | Self::CreateTempFolder { error, .. }
            | Self::WriteSchemaFile { error, .. }
            | Self::WriteOutput { error }
            | Self::FindPath { error, .. }
            | Self::ReadValue { error, .. } => Some(error),
            Self::InvalidType { error, .. }
            | Self::DecodeValue { error, .. }
            | Self::EncodeValue { error, .. } => Some(error),
            Self::NotFormatted { .. }
            | Self::FileNotInProject { .. }
            | Self::Git { .. }
            | Self::UnusedOption { .. }
            | Self::MissingOption { .. }
            | Self::InvalidOption { .. } => None,
        }
    }
}

impl Display for CliError {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::ReadSchemaFile { .. } => f.write_str("could not read the schema file"),
            Self::CreateTempFolder { .. } => f.write_str("could not create the temporary folder"),
            Self::WriteSchemaFile { .. } => f.write_str("could not write the schema file"),
            Self::NotFormatted { .. } => f.write_str("the schema file isn't formatted"),
            Self::WriteOutput { .. } => f.write_str("could not write the output"),
            Self::FindPath { .. } => f.write_str("could not find the path"),
            Self::FileNotInProject { .. } => {
                f.write_str("the schema file is not part of the project in the root folder")
            }
            Self::Git { .. } => f.write_str("the git command failed"),
            Self::UnusedOption { language, option } => {
                write!(f, "the {language} generator doesn't use `--{option}`")
            }
            Self::MissingOption { language, option } => {
                write!(f, "the {language} generator needs `--{option}`")
            }
            Self::InvalidOption {
                language,
                option,
                message,
                ..
            } => write!(
                f,
                "invalid `--{option}` of the {language} generator: {message}"
            ),
            Self::ReadValue { .. } => f.write_str("could not read the value"),
            Self::InvalidType { .. } => f.write_str("the type of the value isn't valid"),
            Self::DecodeValue { .. } => f.write_str("could not decode the value"),
            Self::EncodeValue { .. } => f.write_str("could not encode the value"),
        }
    }
}
