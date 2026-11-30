use crate::CliError;
use clap::Subcommand;
use clerr::Report;
use proto_packet_compile::{Compiler, ProjectReader};
use proto_packet_gen::Generator;
use proto_packet_gen::rust::RustGenerator;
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

    /// Generates the Rust code of a schema file & prints its files.
    Gen {
        /// The schema file.
        file: PathBuf,

        /// The root folder of the project. Without it the schema file is a project of its own.
        #[arg(long)]
        root: Option<PathBuf>,

        /// Also implements serde for the generated types. (see the `serde` feature of the runtime)
        #[arg(long)]
        serde: bool,
    },

    /// Compiles the project in a source folder to Rust code in a target folder.
    Compile {
        /// The source folder.
        source: PathBuf,

        /// The target folder.
        target: PathBuf,

        /// Also implements serde for the generated types. (see the `serde` feature of the runtime)
        #[arg(long)]
        serde: bool,
    },
}

impl Command {
    //! Run

    /// Runs the command.
    pub fn run(&self) -> Result<(), Vec<Report>> {
        match self {
            Self::Parse { file } => self.parse(file.as_path()),
            Self::Validate { file } => self.validate(file.as_path()),
            Self::Gen { file, root, .. } => self.generate(file.as_path(), root.as_deref()),
            Self::Compile { source, target, .. } => {
                self.compile(source.as_path(), target.as_path())
            }
        }
    }
}

impl Command {
    //! Compiler

    /// Creates the compiler of Rust code.
    pub(crate) fn compiler(&self) -> Compiler {
        Compiler::new(Box::new(self.generator()))
    }

    /// Creates the reader of projects, which accepts the config of the generator.
    pub(crate) fn project_reader(&self) -> ProjectReader {
        ProjectReader::new(vec![self.generator().config_mod()])
    }

    /// Creates the generator of Rust code, with serde when the `--serde` flag is set.
    pub(crate) fn generator(&self) -> RustGenerator {
        let serde: bool = matches!(
            self,
            Self::Gen { serde: true, .. } | Self::Compile { serde: true, .. }
        );
        RustGenerator::default().with_serde(serde)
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
