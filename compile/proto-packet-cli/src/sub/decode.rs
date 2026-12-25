use crate::{CliError, Command};
use clerr::Report;
use proto_packet_codec::{Codec, CodecError};
use proto_packet_tree::{LinkedProject, TypeTag};
use std::path::Path;

impl Command {
    //! Decode

    /// Decodes a value of the type with the `type_text` and prints its JSON.
    ///
    /// # Note
    /// - The type is one of the project in the `source` folder.
    /// - The value is read from the `file`, or from the standard input without one.
    pub(crate) fn decode(
        &self,
        source: &Path,
        type_text: &str,
        file: Option<&Path>,
    ) -> Result<(), Vec<Report>> {
        let project: LinkedProject = self.link(source)?;
        let codec: Codec<'_> = Codec::new(&project);
        let type_tag: TypeTag = self.value_type(&codec, type_text)?;
        let bytes: Vec<u8> = self.read_value(file)?;
        let json: String =
            codec
                .decode(&type_tag, bytes.as_slice())
                .map_err(|error: CodecError| {
                    let type_text: String = type_text.to_string();
                    vec![CliError::DecodeValue { type_text, error }.report()]
                })?;
        self.print(format!("{json}\n").as_str())
    }
}
