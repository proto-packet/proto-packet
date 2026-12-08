use crate::typescript::{Dialect, ScriptGenerator};
use crate::{GenError, GeneratedFileQueue, Generator, Language};
use proto_packet_tree::{LinkedProject, ModPathRef, SchemaFile};
use std::path::PathBuf;

/// A generator of JavaScript code.
///
/// # Note
/// - The code is plain ESM that runs in Node.js & in browsers with no build step.
/// - Each `.js` file has a `.d.ts` file of its types beside it.
/// - The TypeScript generator writes the same code, so it does the work.
#[must_use]
#[derive(Copy, Clone, Debug, Default)]
pub struct JavaScriptGenerator;

impl JavaScriptGenerator {
    //! Constants

    /// The language of the generator.
    pub(crate) const LANGUAGE: Language = Language::JavaScript;

    /// The generator of the script code.
    const SCRIPT: ScriptGenerator = ScriptGenerator::new(Dialect::JavaScript);
}

impl Generator for JavaScriptGenerator {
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
