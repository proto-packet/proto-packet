use crate::typescript::{Dialect, ScriptGenerator};
use crate::{GenError, GeneratedFileQueue, Generator, Language};
use proto_packet_tree::{LinkedProject, ModPathRef, SchemaFile};
use std::path::PathBuf;

/// A generator of JavaScript code.
///
/// # Note
/// - The code is plain ESM that runs in Node.js and in browsers with no build step.
/// - Each `.js` file has a `.d.ts` file of its types beside it.
/// - The TypeScript generator writes the same code, so it does the work.
#[must_use]
#[derive(Clone, Debug)]
pub struct JavaScriptGenerator {
    script: ScriptGenerator,
}

impl Default for JavaScriptGenerator {
    fn default() -> Self {
        Self {
            script: ScriptGenerator::new(Dialect::JavaScript),
        }
    }
}

impl JavaScriptGenerator {
    //! Constants

    /// The language of the generator.
    pub(crate) const LANGUAGE: Language = Language::JavaScript;
}

impl JavaScriptGenerator {
    //! Package

    /// Gets the npm package name of the target folder. (ex: `@example/model`)
    pub fn package(&self) -> Option<&str> {
        self.script.package()
    }

    /// Sets the `package`. Returns the generator itself. (see [Self::package])
    pub fn with_package(mut self, package: Option<String>) -> Self {
        self.script = self.script.with_package(package);
        self
    }

    /// Checks if the `package` is a valid npm package name or subpath.
    #[must_use]
    pub fn is_package(package: &str) -> bool {
        ScriptGenerator::is_package(package)
    }
}

impl Generator for JavaScriptGenerator {
    fn language(&self) -> Language {
        Self::LANGUAGE
    }

    fn check(&self, project: &LinkedProject) -> Result<(), GenError> {
        self.script.check(project)
    }

    fn generate(
        &self,
        project: &LinkedProject,
        queue: &GeneratedFileQueue,
    ) -> Result<(), GenError> {
        self.script.generate(project, queue)
    }

    fn type_paths(&self, mod_path: ModPathRef<'_>, schema_file: &SchemaFile) -> Vec<PathBuf> {
        self.script.type_paths(mod_path, schema_file)
    }
}
