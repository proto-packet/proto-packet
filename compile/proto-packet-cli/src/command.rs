use crate::CliError;
use clap::Subcommand;
use clerr::{Report, Severity, colored};
use proto_packet_compile::{CompileError, Compiler, FileWarnings, ProjectConfig, ProjectReader};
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
    /// Parses a schema file and prints its syntax tree.
    Parse {
        /// The schema file.
        file: PathBuf,
    },

    /// Validates a schema file and prints its semantic tree.
    Validate {
        /// The schema file.
        file: PathBuf,
    },

    /// Generates the code of a schema file and prints its files.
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
        /// It is the root package in Java and Kotlin, the root namespace in C# and C++, the prefix
        /// of the names in C, the import path of the target folder in Go (which needs it) and
        /// Python, and the npm package of the target folder in JavaScript and TypeScript. Without
        /// it, the package is the one in the `packages` of the project's config file.
        #[arg(long)]
        package: Option<String>,
        /// Also implements serde for the generated Rust types. (see the runtime's `serde` feature)
        #[arg(long)]
        serde: bool,
        /// Gates the generated Rust serde impls behind a Cargo feature. (ex: `serde`)
        #[arg(long, value_name = "FEATURE")]
        serde_feature: Option<String>,

        /// Generates only the TypeScript types of the JSON, with no codecs and no runtime.
        ///
        /// The type of each schema type is what `JSON.parse` gets from the JSON of its values, for a
        /// program that reads and sends JSON without the codecs. A service has none.
        #[arg(long)]
        json_types: bool,

        /// Generates coroutines for the calls of the C++ and Kotlin services and clients.
        ///
        /// The `suspend` calls of Kotlin need the `proto-packet-coroutines` library.
        #[arg(long)]
        coroutines: bool,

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

        /// Checks the generation of only the TypeScript types of the JSON.
        #[arg(long)]
        json_types: bool,

        /// Checks the generation of coroutines for the calls of the C++ and Kotlin services and
        /// clients.
        #[arg(long)]
        coroutines: bool,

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

        /// Doesn't report a renamed field or case, which only JSON, YAML and the generated code
        /// see, or a removed or changed sub-service, which only the generated code sees.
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
        /// It is the root package in Java and Kotlin, the root namespace in C# and C++, the prefix
        /// of the names in C, the import path of the target folder in Go (which needs it) and
        /// Python, and the npm package of the target folder in JavaScript and TypeScript. Without
        /// it, the package is the one in the `packages` of the project's config file.
        #[arg(long)]
        package: Option<String>,
        /// Also implements serde for the generated Rust types. (see the runtime's `serde` feature)
        #[arg(long)]
        serde: bool,
        /// Gates the generated Rust serde impls behind a Cargo feature. (ex: `serde`)
        #[arg(long, value_name = "FEATURE")]
        serde_feature: Option<String>,

        /// Generates only the TypeScript types of the JSON, with no codecs and no runtime.
        ///
        /// The type of each schema type is what `JSON.parse` gets from the JSON of its values, for a
        /// program that reads and sends JSON without the codecs. A service has none.
        #[arg(long)]
        json_types: bool,

        /// Generates coroutines for the calls of the C++ and Kotlin services and clients.
        ///
        /// The `suspend` calls of Kotlin need the `proto-packet-coroutines` library.
        #[arg(long)]
        coroutines: bool,

        /// Reports the warnings as errors, so the command fails when there are any.
        #[arg(long)]
        deny_warnings: bool,
    },

    /// Decodes a value and prints its JSON.
    ///
    /// The JSON is the one that the generated code of every language writes.
    Decode {
        /// The source folder.
        source: PathBuf,

        /// The type of the value, with its mod path. (ex: `deck.cards.Card`)
        #[arg(value_name = "TYPE")]
        type_text: String,

        /// The file of the encoded value. Without it the value is read from the standard input.
        file: Option<PathBuf>,
    },

    /// Encodes the JSON of a value and prints its bytes.
    Encode {
        /// The source folder.
        source: PathBuf,

        /// The type of the value, with its mod path. (ex: `deck.cards.Card`)
        #[arg(value_name = "TYPE")]
        type_text: String,

        /// The file of the JSON. Without it the JSON is read from the standard input.
        file: Option<PathBuf>,
    },

    /// Runs the language server, which an editor starts to check, format and navigate schema files.
    Lsp,
}

/// The options of the generator of a command.
#[derive(Copy, Clone, Debug)]
struct GeneratorOptions<'a> {
    /// The `--lang`.
    language: Language,

    /// The `--package`.
    package: Option<&'a str>,

    /// The `--serde` flag.
    serde: bool,

    /// The `--serde-feature`.
    serde_feature: Option<&'a str>,

    /// The `--json-types` flag.
    json_types: bool,

    /// The `--coroutines` flag.
    coroutines: bool,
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
            Self::Decode {
                source,
                type_text,
                file,
            } => self.decode(source.as_path(), type_text.as_str(), file.as_deref()),
            Self::Encode {
                source,
                type_text,
                file,
            } => self.encode(source.as_path(), type_text.as_str(), file.as_deref()),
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
    ///
    /// # Note
    /// - The `root` is the root folder of the project. (see [Command::generator])
    pub(crate) fn compiler(&self, root: Option<&Path>) -> Result<Compiler, Vec<Report>> {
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
        Ok(Compiler::new(self.generator(root)?).with_deny_warnings(deny_warnings))
    }
}

impl Command {
    //! Generator

    /// Parses the `--lang` of a command, which is the config mod of the language. (ex: `java`)
    fn parse_language(text: &str) -> Result<Language, String> {
        Language::from_config_mod(text).ok_or_else(|| {
            let names: Vec<&str> = Language::config_mods();
            format!("expected one of: {}", names.join(", "))
        })
    }

    /// Gets the options of the generator of the command.
    ///
    /// # Note
    /// - A command without a language generates Rust code. (ex: `check`)
    fn generator_options(&self) -> GeneratorOptions<'_> {
        match self {
            Self::Gen {
                lang,
                package,
                serde,
                serde_feature,
                json_types,
                coroutines,
                ..
            }
            | Self::Check {
                lang,
                package,
                serde,
                serde_feature,
                json_types,
                coroutines,
                ..
            }
            | Self::Compile {
                lang,
                package,
                serde,
                serde_feature,
                json_types,
                coroutines,
                ..
            } => GeneratorOptions {
                language: *lang,
                package: package.as_deref(),
                serde: *serde,
                serde_feature: serde_feature.as_deref(),
                json_types: *json_types,
                coroutines: *coroutines,
            },
            _ => GeneratorOptions {
                language: Language::Rust,
                package: None,
                serde: false,
                serde_feature: None,
                json_types: false,
                coroutines: false,
            },
        }
    }

    /// Creates the generator of the language of the command, with its options.
    ///
    /// # Note
    /// - Without a `--package`, the package is the one in the config file of the `root` folder.
    /// - The Rust options add to the ones in the config file.
    ///
    /// # Errors
    /// - A `--package`, `--serde`, `--serde-feature`, `--json-types`, or `--coroutines` the language
    ///   doesn't use.
    /// - A `--package` the language needs.
    /// - A `--package` or `--serde-feature` the language can't use. (ex: `app::std` in C++)
    pub(crate) fn generator(&self, root: Option<&Path>) -> Result<Box<dyn Generator>, Vec<Report>> {
        let options: GeneratorOptions<'_> = self.generator_options();
        let language: Language = options.language;
        let config: ProjectConfig = self.config(root)?;
        let package: Option<String> = match options.package {
            Some(package) => Some(package.to_string()),
            None => config.packages().package(language).map(str::to_string),
        };
        self.check_generator_options(GeneratorOptions {
            package: package.as_deref(),
            ..options
        })
        .map_err(|error: CliError| vec![error.report()])?;
        Ok(match language {
            Language::C => Box::new(CGenerator::default().with_package(package)),
            Language::Cpp => Box::new(
                CppGenerator::default()
                    .with_package(package)
                    .with_coroutines(options.coroutines),
            ),
            Language::CSharp => Box::new(CSharpGenerator::default().with_package(package)),
            Language::Go => Box::new(GoGenerator::default().with_package(package)),
            Language::Java => Box::new(JavaGenerator::default().with_package(package)),
            Language::JavaScript => Box::new(JavaScriptGenerator::default().with_package(package)),
            Language::Kotlin => Box::new(
                KotlinGenerator::default()
                    .with_package(package)
                    .with_coroutines(options.coroutines),
            ),
            Language::Python => Box::new(PythonGenerator::default().with_package(package)),
            Language::Rust => {
                let mut generator: RustGenerator = config.rust().generator();
                if options.serde {
                    generator.set_serde(true);
                }
                if let Some(feature) = options.serde_feature {
                    generator.set_serde_feature(Some(feature.to_string()));
                }
                Box::new(generator)
            }
            Language::TypeScript => Box::new(
                TypeScriptGenerator::default()
                    .with_package(package)
                    .with_json_types(options.json_types),
            ),
        })
    }

    /// Gets the config of the project in the `root` folder, which is the default without one.
    fn config(&self, root: Option<&Path>) -> Result<ProjectConfig, Vec<Report>> {
        let Some(root) = root else {
            return Ok(ProjectConfig::default());
        };
        let config: Option<(PathBuf, ProjectConfig)> = ProjectReader::new(Vec::default())
            .read_config(root)
            .map_err(|error: CompileError| error.reports())?;
        Ok(config
            .map(|(_, config): (PathBuf, ProjectConfig)| config)
            .unwrap_or_default())
    }

    /// Checks that the language of the `options` uses them and that their values are valid.
    fn check_generator_options(&self, options: GeneratorOptions<'_>) -> Result<(), CliError> {
        let GeneratorOptions {
            language,
            package,
            serde,
            serde_feature,
            json_types,
            coroutines,
        } = options;
        if package.is_some() && !language.has_package() {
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
        if json_types && language != Language::TypeScript {
            return Err(CliError::UnusedOption {
                language,
                option: "json-types",
            });
        }
        if coroutines && !matches!(language, Language::Cpp | Language::Kotlin) {
            return Err(CliError::UnusedOption {
                language,
                option: "coroutines",
            });
        }
        Ok(())
    }

    /// Checks that the `package` is valid for the `language`.
    fn check_package(&self, language: Language, package: &str) -> Result<(), CliError> {
        language
            .check_package(package)
            .map_err(|message: &'static str| CliError::InvalidOption {
                language,
                option: "package",
                value: package.to_string(),
                message,
            })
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
    pub(crate) fn print(&self, text: &str) -> Result<(), Vec<Report>> {
        self.print_bytes(text.as_bytes())
    }

    /// Prints the `bytes` to the standard output.
    ///
    /// # Note
    /// - A closed output ends the command quietly. (ex: `packet parse a.pps | head`)
    pub(crate) fn print_bytes(&self, bytes: &[u8]) -> Result<(), Vec<Report>> {
        let mut stdout: StdoutLock<'_> = std::io::stdout().lock();
        let result: Result<(), Error> = stdout.write_all(bytes).and_then(|()| stdout.flush());
        match result {
            Ok(()) => Ok(()),
            Err(error) if error.kind() == ErrorKind::BrokenPipe => Ok(()),
            Err(error) => Err(vec![CliError::WriteOutput { error }.report()]),
        }
    }
}
