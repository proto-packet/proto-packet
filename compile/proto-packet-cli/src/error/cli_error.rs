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
}

impl CliError {
    //! Properties

    /// Gets the code.
    pub const fn code(&self) -> &'static str {
        match self {
            Self::ReadSchemaFile { .. } => "CLI_READ_SCHEMA_FILE",
            Self::WriteOutput { .. } => "CLI_WRITE_OUTPUT",
        }
    }
}

impl CliError {
    //! Report

    /// Creates the report of the error.
    pub fn report(&self) -> Report {
        let mut properties: Properties = Properties::default();
        match self {
            Self::ReadSchemaFile { path, error } => {
                properties.add_property("path", path.display().to_string());
                properties.add_property("error", error.to_string());
            }
            Self::WriteOutput { error } => {
                properties.add_property("error", error.to_string());
            }
        }
        Report::from(Code::error(self.code(), self.to_string())).with_entry(properties)
    }
}

impl std::error::Error for CliError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::ReadSchemaFile { error, .. } | Self::WriteOutput { error } => Some(error),
        }
    }
}

impl Display for CliError {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::ReadSchemaFile { .. } => f.write_str("could not read the schema file"),
            Self::WriteOutput { .. } => f.write_str("could not write the output"),
        }
    }
}
