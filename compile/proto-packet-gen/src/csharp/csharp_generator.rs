use crate::{ConfigChecker, GenError, GeneratedFileQueue, Generator, Language};
use proto_packet_tree::{LinkedProject, ModPathRef, SchemaFile, TypeDec};
use std::path::PathBuf;

/// A generator of C# code.
#[must_use]
#[derive(Clone, Debug, Default)]
pub struct CSharpGenerator {
    package: Option<String>,
}

impl CSharpGenerator {
    //! Constants

    /// The language of the generator.
    pub(crate) const LANGUAGE: Language = Language::CSharp;
}

impl CSharpGenerator {
    //! Package

    /// Gets the root namespace of the generated code. (ex: `App.Model`)
    pub fn package(&self) -> Option<&str> {
        self.package.as_deref()
    }

    /// Sets the `package`. Returns the generator itself. (see [Self::package])
    pub fn with_package(mut self, package: Option<String>) -> Self {
        self.package = package;
        self
    }
}

impl Generator for CSharpGenerator {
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
        self.gen_type_dec_files(project, queue)
    }

    fn type_paths(&self, mod_path: ModPathRef<'_>, schema_file: &SchemaFile) -> Vec<PathBuf> {
        let folder: PathBuf = self.mod_folder(mod_path);
        schema_file
            .type_decs()
            .iter()
            .map(|type_dec: &TypeDec| folder.join(self.type_dec_file_name(type_dec)))
            .collect()
    }
}
