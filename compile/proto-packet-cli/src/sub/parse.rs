use crate::Command;
use clerr::Report;
use proto_packet_parse::{ParseError, SchemaFileTree};
use std::path::Path;

impl Command {
    //! Parse

    /// Parses the schema `file` & prints its syntax tree.
    pub(crate) fn parse(&self, file: &Path) -> Result<(), Vec<Report>> {
        let source: String = self.read(file)?;
        let file_name: String = file.display().to_string();
        let tree: SchemaFileTree = self.parse_tree(file_name.as_str(), source.as_str())?;
        self.print(format!("{tree:#?}\n").as_str())
    }

    /// Parses the `source` of the schema file with the `file_name`.
    pub(crate) fn parse_tree(
        &self,
        file_name: &str,
        source: &str,
    ) -> Result<SchemaFileTree, Vec<Report>> {
        SchemaFileTree::parse_source(source).map_err(|errors: Vec<ParseError>| {
            errors
                .iter()
                .map(|error: &ParseError| error.report(file_name, source))
                .collect()
        })
    }
}
