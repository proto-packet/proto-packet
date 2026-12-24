use crate::jvm::{JvmFileGenerator, JvmGenerator, JvmNames, is_jvm_package};
use crate::{ConfigChecker, GenError, GeneratedFileQueue, Generator, Language};
use proto_packet_tree::{LinkedProject, ModPathRef, SchemaFile, Service, TypeDec};
use std::path::PathBuf;

/// A generator of Kotlin code.
#[must_use]
#[derive(Clone, Debug, Default)]
pub struct KotlinGenerator {
    package: Option<String>,
    coroutines: bool,
}

impl KotlinGenerator {
    //! Constants

    /// The language of the generator.
    pub(crate) const LANGUAGE: Language = Language::Kotlin;
}

impl KotlinGenerator {
    //! Package

    /// Gets the root package of the generated code. (ex: `com.example.model`)
    pub fn package(&self) -> Option<&str> {
        self.package.as_deref()
    }

    /// Sets the `package`. Returns the generator itself. (see [Self::package])
    pub fn with_package(mut self, package: Option<String>) -> Self {
        self.package = package;
        self
    }

    /// Checks if the `package` is a dotted package of Kotlin identifiers.
    #[must_use]
    pub fn is_package(package: &str) -> bool {
        is_jvm_package(package)
    }
}

impl KotlinGenerator {
    //! Coroutines

    /// Checks if the calls of the services and the clients are `suspend` functions.
    ///
    /// # Note
    /// - The code of a service then needs the `proto-packet-coroutines` library.
    #[must_use]
    pub const fn is_coroutines(&self) -> bool {
        self.coroutines
    }

    /// Sets if the calls are `suspend` functions. Returns the generator itself. (see
    /// [Self::is_coroutines])
    pub const fn with_coroutines(mut self, coroutines: bool) -> Self {
        self.coroutines = coroutines;
        self
    }
}

impl JvmGenerator for KotlinGenerator {
    const PACKAGE_ROOTS: &'static [&'static str] = &["io", "java", "kotlin"];

    const DEFAULT_PACKAGES: &'static [&'static str] = &[
        "java.lang",
        "kotlin",
        "kotlin.collections",
        "kotlin.jvm",
        "kotlin.text",
    ];

    const DEFAULT_TYPES: &'static str = "";

    const DOC_REFERENCES: &'static [&'static str] = &["[", "@see ", "@throws ", "@exception "];

    const ESCAPED_CHARS: &'static [char] = &['"', '\\', '$'];

    const EXTENSION: &'static str = "kt";

    fn root_package(&self) -> Option<&str> {
        self.package()
    }

    fn escape_keyword(&self, name: &str) -> String {
        self.ident(name)
    }

    fn type_dec_name(&self, type_dec: &TypeDec) -> String {
        self.type_name(type_dec)
    }

    fn service_class_name(&self, service: &Service) -> String {
        format!("{}Service", Self::LANGUAGE.type_name(service))
    }

    fn service_client_name(&self, service: &Service) -> String {
        format!("{}Client", Self::LANGUAGE.type_name(service))
    }
}

impl Generator for KotlinGenerator {
    fn language(&self) -> Language {
        Self::LANGUAGE
    }

    fn check(&self, project: &LinkedProject) -> Result<(), GenError> {
        ConfigChecker::new(Self::LANGUAGE).check(project)?;
        self.check_names(project)
    }

    fn generate(
        &self,
        project: &LinkedProject,
        queue: &GeneratedFileQueue,
    ) -> Result<(), GenError> {
        self.check(project)?;
        self.gen_files(project, queue)
    }

    fn type_paths(&self, mod_path: ModPathRef<'_>, schema_file: &SchemaFile) -> Vec<PathBuf> {
        schema_file
            .type_decs()
            .iter()
            .flat_map(|type_dec: &TypeDec| self.type_dec_paths(mod_path, type_dec))
            .collect()
    }
}
