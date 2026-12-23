use crate::{GenError, GeneratedFileQueue, Language};
use proto_packet_tree::{LinkedProject, ModPathRef, SchemaFile};
use std::path::PathBuf;

/// A generator of the code of one language.
pub trait Generator: Send + Sync {
    /// Gets the language of the generated code.
    fn language(&self) -> Language;

    /// Checks that the code of the `project` can be generated, without generating it.
    fn check(&self, project: &LinkedProject) -> Result<(), GenError>;

    /// Generates the files of the `project` into the `queue`.
    ///
    /// # Note
    /// - A project whose names conflict in the generated code fails before generating any file.
    /// - The structs of the `project` must be within the size and depth limits the compiler checks.
    fn generate(&self, project: &LinkedProject, queue: &GeneratedFileQueue)
    -> Result<(), GenError>;

    /// Gets the paths of the files and folders written for the types of a schema file.
    ///
    /// # Note
    /// - The schema file has the `mod_path` and is the `schema_file`.
    /// - A path is in the target folder, and a folder holds every file in it.
    fn type_paths(&self, mod_path: ModPathRef<'_>, schema_file: &SchemaFile) -> Vec<PathBuf>;
}
