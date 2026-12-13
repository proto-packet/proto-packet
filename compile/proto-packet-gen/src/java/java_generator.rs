use crate::jvm::JvmGenerator;
use crate::{ConfigChecker, GenError, GeneratedFileQueue, Generator, Language};
use proto_packet_tree::{LinkedProject, ModPathRef, SchemaFile, Service, TypeDec};
use std::path::PathBuf;

/// A generator of Java code.
#[must_use]
#[derive(Clone, Debug, Default)]
pub struct JavaGenerator {
    package: Option<String>,
}

impl JavaGenerator {
    //! Constants

    /// The language of the generator.
    pub(crate) const LANGUAGE: Language = Language::Java;
}

impl JavaGenerator {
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

    /// Checks if the `package` is a dotted package of Java identifiers.
    #[must_use]
    pub fn is_package(package: &str) -> bool {
        !package.is_empty()
            && package.split('.').all(|name: &str| {
                name.starts_with(|c: char| c.is_ascii_alphabetic())
                    && name
                        .chars()
                        .all(|c: char| c.is_ascii_alphanumeric() || c == '_')
            })
    }
}

impl JvmGenerator for JavaGenerator {
    const PACKAGE_ROOTS: &'static [&'static str] = &["io", "java"];

    const EXTENSION: &'static str = "java";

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

impl Generator for JavaGenerator {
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
