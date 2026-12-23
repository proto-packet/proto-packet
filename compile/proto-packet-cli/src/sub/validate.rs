use crate::Command;
use clerr::Report;
use proto_packet_compile::CompileError;
use proto_packet_tree::SchemaFile;
use std::path::Path;

impl Command {
    //! Validate

    /// Validates the schema `file` and prints its semantic tree.
    pub(crate) fn validate(&self, file: &Path) -> Result<(), Vec<Report>> {
        let source: String = self.read(file)?;
        let schema_file: SchemaFile = self
            .compiler(None)?
            .project_reader()
            .schema_file(file, source)
            .map_err(|error: CompileError| error.reports())?;
        self.print(format!("{schema_file:#?}\n").as_str())
    }
}
