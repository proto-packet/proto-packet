use crate::CliError;
use clap::Subcommand;
use clerr::Report;
use std::io::{Error, ErrorKind, StdoutLock, Write};
use std::path::{Path, PathBuf};

/// A command of the compiler.
#[must_use]
#[derive(Debug, Subcommand)]
pub enum Command {
    /// Parses a schema file & prints its syntax tree.
    Parse {
        /// The schema file.
        file: PathBuf,
    },

    /// Validates a schema file & prints its semantic tree.
    Validate {
        /// The schema file.
        file: PathBuf,
    },
}

impl Command {
    //! Run

    /// Runs the command.
    pub fn run(&self) -> Result<(), Vec<Report>> {
        match self {
            Self::Parse { file } => self.parse(file.as_path()),
            Self::Validate { file } => self.validate(file.as_path()),
        }
    }
}

impl Command {
    //! Read

    /// Reads the schema `file`.
    pub(crate) fn read(&self, file: &Path) -> Result<String, Vec<Report>> {
        std::fs::read_to_string(file).map_err(|error: Error| {
            vec![
                CliError::ReadSchemaFile {
                    path: file.to_path_buf(),
                    error,
                }
                .report(),
            ]
        })
    }
}

impl Command {
    //! Print

    /// Prints the `text` to the standard output.
    ///
    /// # Note
    /// - A closed output ends the command quietly. (ex: `packet parse a.pps | head`)
    pub(crate) fn print(&self, text: &str) -> Result<(), Vec<Report>> {
        let mut stdout: StdoutLock<'_> = std::io::stdout().lock();
        let result: Result<(), Error> = stdout
            .write_all(text.as_bytes())
            .and_then(|()| stdout.flush());
        match result {
            Ok(()) => Ok(()),
            Err(error) if error.kind() == ErrorKind::BrokenPipe => Ok(()),
            Err(error) => Err(vec![CliError::WriteOutput { error }.report()]),
        }
    }
}
