use crate::CliError;
use clap::Subcommand;
use clerr::{Report, Severity, colored};
use proto_packet_compile::{Compiler, FileWarnings};
use proto_packet_gen::rust::RustGenerator;
use std::io::{Error, ErrorKind, IsTerminal, StderrLock, StdoutLock, Write};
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

        /// Reports the warnings as errors, so the command fails when there are any.
        #[arg(long)]
        deny_warnings: bool,
    },

    /// Checks the project in a source folder & prints its warnings, without generating code.
    Check {
        /// The source folder.
        source: PathBuf,

        /// Reports the warnings as errors, so the command fails when there are any.
        #[arg(long)]
        deny_warnings: bool,
    },

    /// Checks a new version of a project for changes that break the data of an old version.
    Breaking {
        /// The folder of the old version of the project, or of the project with `--against`.
        old: PathBuf,

        /// The folder of the new version of the project.
        new: Option<PathBuf>,

        /// The git ref of the old version, instead of an old folder. (ex: `master`) [default: HEAD]
        #[arg(long, value_name = "REF", conflicts_with = "new")]
        against: Option<String>,

        /// Doesn't report a renamed field or case, which only JSON, YAML & the generated code see.
        #[arg(long)]
        ignore_renames: bool,
    },

    /// Formats schema files in place.
    Fmt {
        /// The schema files, & the folders whose schema files are formatted.
        paths: Vec<PathBuf>,

        /// Only checks that the schema files are formatted, without changing them.
        #[arg(long)]
        check: bool,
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

        /// Reports the warnings as errors, so the command fails when there are any.
        #[arg(long)]
        deny_warnings: bool,
    },

    /// Runs the language server, which an editor starts to check, format & navigate schema files.
    Lsp,
}

impl Command {
    //! Run

    /// Runs the command.
    pub fn run(&self) -> Result<(), Vec<Report>> {
        match self {
            Self::Parse { file } => self.parse(file.as_path()),
            Self::Validate { file } => self.validate(file.as_path()),
            Self::Gen { file, root, .. } => self.generate(file.as_path(), root.as_deref()),
            Self::Check { source, .. } => self.check(source.as_path()),
            Self::Fmt { paths, check } => self.format(paths.as_slice(), *check),
            Self::Lsp => self.lsp(),
            Self::Breaking {
                old,
                new,
                against,
                ignore_renames,
            } => match new {
                Some(new) => self.breaking(old.as_path(), new.as_path(), *ignore_renames),
                None => self.breaking_against(
                    old.as_path(),
                    against.as_deref().unwrap_or("HEAD"),
                    *ignore_renames,
                ),
            },
            Self::Compile { source, target, .. } => {
                self.compile(source.as_path(), target.as_path())
            }
        }
    }
}

impl Command {
    //! Compiler

    /// Creates the compiler of Rust code, which denies the warnings when `--deny-warnings` is set.
    pub(crate) fn compiler(&self) -> Compiler {
        let deny_warnings: bool = matches!(
            self,
            Self::Gen {
                deny_warnings: true,
                ..
            } | Self::Check {
                deny_warnings: true,
                ..
            } | Self::Compile {
                deny_warnings: true,
                ..
            }
        );
        Compiler::new(Box::new(self.generator())).with_deny_warnings(deny_warnings)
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

    /// Prints the `reports` to the standard error, with colors only when it is a terminal.
    pub(crate) fn print_reports(&self, reports: &[Report]) {
        colored::control::set_override(std::io::stderr().is_terminal());
        let mut stderr: StderrLock<'_> = std::io::stderr().lock();
        for report in reports {
            let _: Result<(), Error> = writeln!(stderr, "{report}\n");
        }
    }

    /// Prints the `warnings` to the standard error.
    pub(crate) fn print_warnings(&self, warnings: &[FileWarnings]) {
        let reports: Vec<Report> = warnings
            .iter()
            .flat_map(|file: &FileWarnings| file.reports(Severity::Warning))
            .collect();
        self.print_reports(reports.as_slice());
    }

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
