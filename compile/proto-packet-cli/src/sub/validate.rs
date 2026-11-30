use crate::Command;
use clerr::Report;
use proto_packet_gen::Generator;
use proto_packet_parse::SchemaFileTree;
use proto_packet_tree::SchemaFile;
use proto_packet_validate::{SchemaFileValidator, ValidateError};
use std::path::Path;

impl Command {
    //! Validate

    /// Validates the schema `file` & prints its semantic tree.
    pub(crate) fn validate(&self, file: &Path) -> Result<(), Vec<Report>> {
        let source: String = self.read(file)?;
        let file_name: String = file.display().to_string();
        let schema_file: SchemaFile = self.validate_source(file_name.as_str(), source.as_str())?;
        self.print(format!("{schema_file:#?}\n").as_str())
    }

    /// Validates the `source` of the schema file with the `file_name`.
    pub(crate) fn validate_source(
        &self,
        file_name: &str,
        source: &str,
    ) -> Result<SchemaFile, Vec<Report>> {
        let tree: SchemaFileTree = self.parse_tree(file_name, source)?;
        let config_mods: [&str; 1] = [self.generator().config_mod()];
        SchemaFileValidator::new(source, &config_mods)
            .validate(&tree)
            .map_err(|errors: Vec<ValidateError>| {
                errors
                    .iter()
                    .map(|error: &ValidateError| error.report(file_name, source))
                    .collect()
            })
    }
}
