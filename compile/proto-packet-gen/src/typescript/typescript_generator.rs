use crate::typescript::{Dialect, ScriptGenerator};
use crate::{GenError, GeneratedFileQueue, Generator, Language};
use proto_packet_tree::{LinkedProject, ModPathRef, SchemaFile};
use std::path::PathBuf;

/// A generator of TypeScript code.
///
/// # Note
/// - The code is strict ESM with only erasable syntax, so Node.js can run it as it is.
/// - It imports the runtime package `proto-packet`, & each other module by its `.ts` path.
#[must_use]
#[derive(Copy, Clone, Debug, Default)]
pub struct TypeScriptGenerator;

impl TypeScriptGenerator {
    //! Constants

    /// The language of the generator.
    pub(crate) const LANGUAGE: Language = Language::TypeScript;

    /// The generator of the script code.
    const SCRIPT: ScriptGenerator = ScriptGenerator::new(Dialect::TypeScript);
}

impl Generator for TypeScriptGenerator {
    fn language(&self) -> Language {
        Self::LANGUAGE
    }

    fn check(&self, project: &LinkedProject) -> Result<(), GenError> {
        Self::SCRIPT.check(project)
    }

    fn generate(
        &self,
        project: &LinkedProject,
        queue: &GeneratedFileQueue,
    ) -> Result<(), GenError> {
        Self::SCRIPT.generate(project, queue)
    }

    fn type_paths(&self, mod_path: ModPathRef<'_>, schema_file: &SchemaFile) -> Vec<PathBuf> {
        Self::SCRIPT.type_paths(mod_path, schema_file)
    }
}
