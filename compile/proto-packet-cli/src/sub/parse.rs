use crate::Command;
use clerr::Report;
use proto_packet_parse::{ParseError, SchemaFileTree};
use std::path::Path;

impl Command {
    //! Parse

    /// Parses the schema `file` and prints its syntax tree.
    pub(crate) fn parse(&self, file: &Path) -> Result<(), Vec<Report>> {
        let source: String = self.read(file)?;
        let file_name: String = file.display().to_string();
        let tree: SchemaFileTree =
            SchemaFileTree::parse_source(source.as_str()).map_err(|errors: Vec<ParseError>| {
                errors
                    .iter()
                    .map(|error: &ParseError| error.report(file_name.as_str(), source.as_str()))
                    .collect::<Vec<Report>>()
            })?;
        self.print(format!("{tree:#?}\n").as_str())
    }
}
