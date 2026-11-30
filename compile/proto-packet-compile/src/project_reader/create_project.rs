use crate::{CompileError, ProjectReader, SchemaSource};
use proto_packet_tree::{ModPath, Project, SchemaFile, TreeError};

impl ProjectReader {
    //! Create Project

    /// Creates the project of the `schema_sources`.
    pub fn create_project(
        &self,
        schema_sources: Vec<SchemaSource>,
    ) -> Result<Project, CompileError> {
        let mut project: Project = Project::default();
        for schema_source in schema_sources {
            let (mod_path, schema_file): (ModPath, SchemaFile) = schema_source.into_schema();
            project
                .add_schema_file(mod_path, schema_file)
                .map_err(|error: TreeError| CompileError::Tree { error })?;
        }
        Ok(project)
    }
}
