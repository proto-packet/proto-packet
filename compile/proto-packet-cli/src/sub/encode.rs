use crate::{CliError, Command};
use clerr::Report;
use proto_packet_codec::{Codec, CodecError};
use proto_packet_tree::{LinkedProject, TypeTag};
use std::path::Path;

impl Command {
    //! Encode

    /// Encodes the JSON of a value of the type with the `type_text` and prints its bytes.
    ///
    /// # Note
    /// - The type is one of the project in the `source` folder.
    /// - The JSON is read from the `file`, or from the standard input without one.
    pub(crate) fn encode(
        &self,
        source: &Path,
        type_text: &str,
        file: Option<&Path>,
    ) -> Result<(), Vec<Report>> {
        let project: LinkedProject = self.link(source)?;
        let codec: Codec<'_> = Codec::new(&project);
        let type_tag: TypeTag = self.value_type(&codec, type_text)?;
        let json: String = self.read_json(file)?;
        let bytes: Vec<u8> =
            codec
                .encode(&type_tag, json.as_str())
                .map_err(|error: CodecError| {
                    let type_text: String = type_text.to_string();
                    vec![CliError::EncodeValue { type_text, error }.report()]
                })?;
        self.print_bytes(bytes.as_slice())
    }
}
