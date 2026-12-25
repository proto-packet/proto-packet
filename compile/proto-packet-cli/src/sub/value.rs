use crate::{CliError, Command};
use clerr::Report;
use proto_packet_codec::{Codec, CodecError};
use proto_packet_compile::{CompileError, Compiler, ProjectSource};
use proto_packet_tree::{LinkedProject, TypeTag};
use std::io::{Error, ErrorKind, Read};
use std::path::Path;

impl Command {
    //! Values

    /// Links the project in the `source` folder.
    pub(crate) fn link(&self, source: &Path) -> Result<LinkedProject, Vec<Report>> {
        let compiler: Compiler = self.compiler(Some(source))?;
        let project: ProjectSource = compiler
            .project_reader()
            .read_project(source)
            .map_err(|error: CompileError| error.reports())?;
        let (_, project, _) = compiler
            .link_project(project)
            .map_err(|error: CompileError| error.reports())?;
        Ok(project)
    }

    /// Gets the type of a value from its `type_text`.
    pub(crate) fn value_type(
        &self,
        codec: &Codec<'_>,
        type_text: &str,
    ) -> Result<TypeTag, Vec<Report>> {
        codec.type_tag(type_text).map_err(|error: CodecError| {
            vec![
                CliError::InvalidType {
                    type_text: type_text.to_string(),
                    error,
                }
                .report(),
            ]
        })
    }

    /// Reads the bytes of a value from the `file`, or from the standard input without one.
    pub(crate) fn read_value(&self, file: Option<&Path>) -> Result<Vec<u8>, Vec<Report>> {
        let mut bytes: Vec<u8> = Vec::default();
        let result: Result<Vec<u8>, Error> = match file {
            Some(file) => std::fs::read(file),
            None => std::io::stdin()
                .lock()
                .read_to_end(&mut bytes)
                .map(|_| bytes),
        };
        result.map_err(|error: Error| self.invalid_input(file, error))
    }

    /// Reads the JSON of a value from the `file`, or from the standard input without one.
    pub(crate) fn read_json(&self, file: Option<&Path>) -> Result<String, Vec<Report>> {
        String::from_utf8(self.read_value(file)?)
            .map_err(|error| self.invalid_input(file, Error::new(ErrorKind::InvalidData, error)))
    }

    /// Gets the reports of the `error` reading the `file`, or the standard input without one.
    fn invalid_input(&self, file: Option<&Path>, error: Error) -> Vec<Report> {
        vec![
            CliError::ReadValue {
                path: file.map(Path::to_path_buf),
                error,
            }
            .report(),
        ]
    }
}
