use crate::typescript::{Dialect, ScriptGenerator};
use crate::{GenError, GeneratedFileQueue, Generator, Language};
use proto_packet_tree::{LinkedProject, ModPathRef, SchemaFile};
use std::path::PathBuf;

/// A generator of TypeScript code.
///
/// # Note
/// - The code is strict ESM with only erasable syntax, so Node.js can run it as it is.
/// - It imports the runtime package `proto-packet`, and each other module by its `.ts` path.
/// - It can be only the types of the JSON, which need no runtime. (see [Self::with_json_types])
#[must_use]
#[derive(Clone, Debug)]
pub struct TypeScriptGenerator {
    script: ScriptGenerator,
}

impl Default for TypeScriptGenerator {
    fn default() -> Self {
        Self {
            script: ScriptGenerator::new(Dialect::TypeScript),
        }
    }
}

impl TypeScriptGenerator {
    //! Constants

    /// The language of the generator.
    pub(crate) const LANGUAGE: Language = Language::TypeScript;
}

impl TypeScriptGenerator {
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

impl TypeScriptGenerator {
    //! JSON Types

    /// Checks if only the types of the JSON are generated.
    ///
    /// # Note
    /// - The type of a schema type is then what `JSON.parse` gets from the JSON of its values.
    /// - The generated code has no codecs and nothing of a service, and doesn't import the runtime.
    #[must_use]
    pub const fn is_json_types(&self) -> bool {
        self.script.is_json_types()
    }

    /// Sets if only the types of the JSON are generated. Returns the generator itself.
    pub fn with_json_types(mut self, json_types: bool) -> Self {
        self.script = self.script.with_json_types(json_types);
        self
    }
}

impl Generator for TypeScriptGenerator {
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
