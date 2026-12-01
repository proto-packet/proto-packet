use clerr::{Code, Properties, Report};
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
}

impl CliError {
    //! Properties

    /// Gets the code.
    pub const fn code(&self) -> &'static str {
        match self {
            Self::ReadSchemaFile { .. } => "CLI_READ_SCHEMA_FILE",
            Self::WriteOutput { .. } => "CLI_WRITE_OUTPUT",
            Self::FindPath { .. } => "CLI_FIND_PATH",
            Self::FileNotInProject { .. } => "CLI_FILE_NOT_IN_PROJECT",
        }
    }
}

impl CliError {
    //! Report

    /// Creates the report of the error.
    pub fn report(&self) -> Report {
        let mut properties: Properties = Properties::default();
        match self {
            Self::ReadSchemaFile { path, error } | Self::FindPath { path, error } => {
                properties.add_property("path", path.display().to_string());
                properties.add_property("error", error.to_string());
            }
            Self::WriteOutput { error } => {
                properties.add_property("error", error.to_string());
            }
            Self::FileNotInProject { path, root } => {
                properties.add_property("path", path.display().to_string());
                properties.add_property("root", root.display().to_string());
            }
        }
        Report::from(Code::error(self.code(), self.to_string())).with_entry(properties)
    }
}

impl std::error::Error for CliError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::ReadSchemaFile { error, .. }
            | Self::WriteOutput { error }
            | Self::FindPath { error, .. } => Some(error),
            Self::FileNotInProject { .. } => None,
        }
    }
}

impl Display for CliError {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::ReadSchemaFile { .. } => f.write_str("could not read the schema file"),
            Self::WriteOutput { .. } => f.write_str("could not write the output"),
            Self::FindPath { .. } => f.write_str("could not find the path"),
            Self::FileNotInProject { .. } => {
                f.write_str("the schema file is not part of the project in the root folder")
            }
        }
    }
}
