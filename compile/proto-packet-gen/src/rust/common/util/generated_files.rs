use crate::GeneratedFile;
use crate::rust::RustGenerator;
use std::path::PathBuf;

impl RustGenerator {
    //! Generated Files

    /// Creates the generated file at the `path` with the `code`.
    ///
    /// # Note
    /// - The code is under the line that marks the file as generated.
    pub(crate) fn generated_file(&self, path: PathBuf, code: String) -> GeneratedFile {
        let content: String = format!(
            "// {}, the ProtoPacket compiler.\n\n{code}",
            GeneratedFile::MARKER
        );
        GeneratedFile::new(path, content)
    }
}
