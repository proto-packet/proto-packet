use crate::CliError;
use clap::Subcommand;
use clerr::{Report, Severity, colored};
use proto_packet_compile::{Compiler, FileWarnings};
use proto_packet_gen::c::CGenerator;
use proto_packet_gen::cpp::CppGenerator;
use proto_packet_gen::csharp::CSharpGenerator;
use proto_packet_gen::go::GoGenerator;
use proto_packet_gen::java::JavaGenerator;
use proto_packet_gen::javascript::JavaScriptGenerator;
use proto_packet_gen::kotlin::KotlinGenerator;
use proto_packet_gen::python::PythonGenerator;
use proto_packet_gen::rust::RustGenerator;
use proto_packet_gen::typescript::TypeScriptGenerator;
use proto_packet_gen::{Generator, Language};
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

    /// Generates the code of a schema file & prints its files.
    Gen {
        /// The schema file.
        file: PathBuf,

        /// The root folder of the project. Without it the schema file is a project of its own.
        #[arg(long)]
        root: Option<PathBuf>,

        /// The language of the generated code. (ex: `java`)
        #[arg(long, default_value = "rust", value_parser = Command::parse_language)]
        lang: Language,
        /// The package of the generated code, for the languages that have one.
        ///
        /// It is the root package in Java & Kotlin, the root namespace in C# & C++, the prefix of
        /// the names in C, & the import path of the target folder in Go, which needs it.
        #[arg(long)]
        package: Option<String>,
        /// Also implements serde for the generated Rust types. (see the runtime's `serde` feature)
        #[arg(long)]
        serde: bool,
        /// Gates the generated Rust serde impls behind a Cargo feature. (ex: `serde`)
        #[arg(long, value_name = "FEATURE")]
        serde_feature: Option<String>,

        /// Reports the warnings as errors, so the command fails when there are any.
        #[arg(long)]
        deny_warnings: bool,
    },

    /// Checks the project in a source folder and prints its warnings, without generating code.
    Check {
        /// The source folder.
        source: PathBuf,

        /// The language to check the generated code for. (ex: `java`)
        #[arg(long, default_value = "rust", value_parser = Command::parse_language)]
        lang: Language,
        /// The package of the generated code, for the languages that have one.
        #[arg(long)]
        package: Option<String>,
        /// Also checks serde code generation for Rust.
        #[arg(long)]
        serde: bool,
        /// Gates the generated Rust serde impls behind a Cargo feature. (ex: `serde`)
        #[arg(long, value_name = "FEATURE")]
        serde_feature: Option<String>,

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
        /// The schema files, and the folders whose schema files are formatted.
        #[arg(required = true)]
        paths: Vec<PathBuf>,

        /// Only checks that the schema files are formatted, without changing them.
        #[arg(long)]
        check: bool,
    },

    /// Compiles the project in a source folder to code in a target folder.
    Compile {
        /// The source folder.
        source: PathBuf,

        /// The target folder.
        target: PathBuf,

        /// The language of the generated code. (ex: `java`)
        #[arg(long, default_value = "rust", value_parser = Command::parse_language)]
        lang: Language,
        /// The package of the generated code, for the languages that have one.
        ///
        /// It is the root package in Java & Kotlin, the root namespace in C# & C++, the prefix of
        /// the names in C, & the import path of the target folder in Go, which needs it.
        #[arg(long)]
        package: Option<String>,
        /// Also implements serde for the generated Rust types. (see the runtime's `serde` feature)
        #[arg(long)]
        serde: bool,
        /// Gates the generated Rust serde impls behind a Cargo feature. (ex: `serde`)
        #[arg(long, value_name = "FEATURE")]
        serde_feature: Option<String>,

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

    /// Creates the compiler of the language, which denies warnings with `--deny-warnings`.
    pub(crate) fn compiler(&self) -> Result<Compiler, Vec<Report>> {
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
        Ok(Compiler::new(self.generator()?).with_deny_warnings(deny_warnings))
    }
}

impl Command {
    //! Generator

    /// The languages whose code has a package. (see `--package`)
    const PACKAGE_LANGUAGES: [Language; 6] = [
        Language::C,
        Language::Cpp,
        Language::CSharp,
        Language::Go,
        Language::Java,
        Language::Kotlin,
    ];

    /// Parses the `--lang` of a command, which is the config mod of the language. (ex: `java`)
    fn parse_language(text: &str) -> Result<Language, String> {
        Language::from_config_mod(text).ok_or_else(|| {
            let names: Vec<&str> = Language::config_mods();
            format!("expected one of: {}", names.join(", "))
        })
    }

    /// Gets the language, the package, the serde flag, and the serde feature of the command.
    ///
    /// # Note
    /// - A command without a language generates Rust code. (ex: `check`)
    fn generator_options(&self) -> (Language, Option<&str>, bool, Option<&str>) {
        match self {
            Self::Gen {
                lang,
                package,
                serde,
                serde_feature,
                ..
            }
            | Self::Check {
                lang,
                package,
                serde,
                serde_feature,
                ..
            }
            | Self::Compile {
                lang,
                package,
                serde,
                serde_feature,
                ..
            } => (*lang, package.as_deref(), *serde, serde_feature.as_deref()),
            _ => (Language::Rust, None, false, None),
        }
    }

    /// Creates the generator of the language of the command, with its options.
    ///
    /// # Errors
    /// - A `--package`, `--serde`, or `--serde-feature` the language doesn't use, or a `--package` it needs.
    /// - A `--package` or `--serde-feature` the language can't use. (ex: `app::std` in C++)
    pub(crate) fn generator(&self) -> Result<Box<dyn Generator>, Vec<Report>> {
        let (language, package, serde, serde_feature): (
            Language,
            Option<&str>,
            bool,
            Option<&str>,
        ) = self.generator_options();
        self.check_generator_options(language, package, serde, serde_feature)
            .map_err(|error: CliError| vec![error.report()])?;
        let package: Option<String> = package.map(str::to_string);
        let serde_feature: Option<String> = serde_feature.map(str::to_string);
        Ok(match language {
            Language::C => Box::new(CGenerator::default().with_package(package)),
            Language::Cpp => Box::new(CppGenerator::default().with_package(package)),
            Language::CSharp => Box::new(CSharpGenerator::default().with_package(package)),
            Language::Go => Box::new(GoGenerator::default().with_package(package)),
            Language::Java => Box::new(JavaGenerator::default().with_package(package)),
            Language::JavaScript => Box::new(JavaScriptGenerator),
            Language::Kotlin => Box::new(KotlinGenerator::default().with_package(package)),
            Language::Python => Box::new(PythonGenerator),
            Language::Rust => Box::new(
                RustGenerator::default()
                    .with_serde(serde)
                    .with_serde_feature(serde_feature),
            ),
            Language::TypeScript => Box::new(TypeScriptGenerator),
        })
    }

    /// Checks that the `language` uses the options and that their values are valid.
    fn check_generator_options(
        &self,
        language: Language,
        package: Option<&str>,
        serde: bool,
        serde_feature: Option<&str>,
    ) -> Result<(), CliError> {
        let has_package: bool = Self::PACKAGE_LANGUAGES.contains(&language);
        if package.is_some() && !has_package {
            return Err(CliError::UnusedOption {
                language,
                option: "package",
            });
        }
        if package.is_none() && language == Language::Go {
            return Err(CliError::MissingOption {
                language,
                option: "package",
            });
        }
        if let Some(package) = package {
            self.check_package(language, package)?;
        }
        if serde && language != Language::Rust {
            return Err(CliError::UnusedOption {
                language,
                option: "serde",
            });
        }
        if let Some(feature) = serde_feature {
            if language != Language::Rust {
                return Err(CliError::UnusedOption {
                    language,
                    option: "serde-feature",
                });
            }
            if !RustGenerator::is_feature(feature) {
                return Err(CliError::InvalidOption {
                    language,
                    option: "serde-feature",
                    value: feature.to_string(),
                    message: "it isn't a valid Cargo feature name",
                });
            }
        }
        Ok(())
    }

    /// Checks that the `package` is valid for the `language`.
    fn check_package(&self, language: Language, package: &str) -> Result<(), CliError> {
        let invalid: Option<&'static str> = match language {
            Language::C if !CGenerator::is_package(package) => {
                Some("it isn't a valid C identifier prefix")
            }
            Language::Cpp if !CppGenerator::is_namespace(package) => {
                Some("it isn't a namespace of identifiers C++ doesn't reserve")
            }
            Language::CSharp if !CSharpGenerator::is_namespace(package) => {
                Some("it isn't a valid C# namespace")
            }
            Language::Go if !GoGenerator::is_import_path(package) => {
                Some("it isn't a valid Go import path")
            }
            Language::Java if !JavaGenerator::is_package(package) => {
                Some("it isn't a valid Java package")
            }
            Language::Kotlin if !KotlinGenerator::is_package(package) => {
                Some("it isn't a valid Kotlin package")
            }
            _ => None,
        };
        match invalid {
            Some(message) => Err(CliError::InvalidOption {
                language,
                option: "package",
                value: package.to_string(),
                message,
            }),
            None => Ok(()),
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
