use crate::csharp::CSharpGenerator;
use crate::{mod_folder, pascal_case};
use proto_packet_tree::{ModNameRef, ModPathRef, TypeDec};
use std::path::PathBuf;

impl CSharpGenerator {
    //! File Names

    /// Gets the folder of the files of the schema file with the `mod_path`.
    ///
    /// # Note
    /// - Each mod name is a folder, in pascal case.
    /// - The folder of an escaped namespace keeps its name. (ex: `Empty` for `Empty_`)
    pub(crate) fn mod_folder(&self, mod_path: ModPathRef<'_>) -> PathBuf {
        mod_folder(mod_path, |mod_name: ModNameRef<'_>| {
            pascal_case(mod_name.value())
        })
    }

    /// Gets the name of the file of the `type_dec`, in the folder of its schema file.
    pub(crate) fn type_dec_file_name(&self, type_dec: &TypeDec) -> String {
        format!("{}.cs", self.type_ident(type_dec))
    }
}
