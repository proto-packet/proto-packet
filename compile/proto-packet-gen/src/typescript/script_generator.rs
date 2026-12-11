use crate::typescript::{Dialect, FileContext};
use crate::{ConfigChecker, GenError, GeneratedFileQueue, Language, ProjectLayout};
use proto_packet_tree::{LinkedProject, ModPathRef, SchemaFile};
use std::path::PathBuf;

/// A generator of script code, shared by the TypeScript & the JavaScript generators.
///
/// # Note
/// - Each schema file is a module, with a type & a codec of the same name for each type.
/// - The codec has the code of the type, & the runtime package `proto-packet` has the rest.
/// - A service is an interface, & a class that dispatches its calls to an implementation.
/// - A service with calls has a client, which makes its calls through a transport.
#[must_use]
#[derive(Copy, Clone, Debug)]
pub(crate) struct ScriptGenerator {
    dialect: Dialect,
}

impl ScriptGenerator {
    //! Construction

    /// Creates a new generator of the code of the `dialect`.
    pub(crate) const fn new(dialect: Dialect) -> Self {
        Self { dialect }
    }
}

impl ScriptGenerator {
    //! Properties

    /// Gets the dialect.
    pub(crate) const fn dialect(&self) -> Dialect {
        self.dialect
    }

    /// Gets the language.
    pub(crate) const fn language(&self) -> Language {
        self.dialect.language()
    }
}

impl ScriptGenerator {
    //! Generate

    /// Checks that the code of the `project` can be generated, without generating it.
    pub(crate) fn check(&self, project: &LinkedProject) -> Result<(), GenError> {
        ConfigChecker::new(self.language()).check(project)?;
        self.check_names(project)
    }

    /// Generates the files of the `project` into the `queue`.
    ///
    /// # Note
    /// - A schema file with no types has no files.
    pub(crate) fn generate(
        &self,
        project: &LinkedProject,
        queue: &GeneratedFileQueue,
    ) -> Result<(), GenError> {
        self.check(project)?;
        let layout: ProjectLayout = ProjectLayout::new(project);
        for (mod_path, schema_file) in project.schema_files() {
            if Self::has_types(schema_file) {
                let context: FileContext<'_> =
                    FileContext::new(*self, project, &layout, mod_path.to_ref(), schema_file);
                for file in context.gen_files() {
                    queue.push(file);
                }
            }
        }
        Ok(())
    }

    /// Gets the paths of the files written for the types of the `schema_file` with the `mod_path`.
    pub(crate) fn type_paths(
        &self,
        mod_path: ModPathRef<'_>,
        schema_file: &SchemaFile,
    ) -> Vec<PathBuf> {
        if Self::has_types(schema_file) {
            self.file_paths(mod_path)
        } else {
            Vec::default()
        }
    }

    /// Checks if the `schema_file` has a type, which each has code.
    fn has_types(schema_file: &SchemaFile) -> bool {
        !schema_file.type_decs().is_empty()
    }
}
