use crate::jvm::JvmGenerator;
use crate::{ConfigChecker, GenError, GeneratedFileQueue, Generator, Language, value_type_decs};
use proto_packet_tree::{LinkedProject, ModPathRef, SchemaFile, TypeDec};
use std::path::PathBuf;

/// A generator of Kotlin code.
#[must_use]
#[derive(Clone, Debug, Default)]
pub struct KotlinGenerator {
    package: Option<String>,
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
}

impl JvmGenerator for KotlinGenerator {
    const PACKAGE_ROOTS: &'static [&'static str] = &["io", "java", "kotlin"];

    fn root_package(&self) -> Option<&str> {
        self.package()
    }

    fn escape_keyword(&self, name: &str) -> String {
        self.ident(name)
    }

    fn type_dec_name(&self, type_dec: &TypeDec) -> String {
        self.type_name(type_dec)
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
        value_type_decs(schema_file)
            .map(|type_dec: &TypeDec| self.type_dec_path(mod_path, type_dec))
            .collect()
    }
}
