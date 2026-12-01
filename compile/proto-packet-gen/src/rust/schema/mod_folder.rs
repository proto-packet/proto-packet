use crate::rust::RustGenerator;
use proto_packet_tree::{ModNameRef, ModPathRef, TypeDec};
use std::path::{Path, PathBuf};

impl RustGenerator {
    //! Mod Folders

    /// Gets the folder of the module with the `mod_path`, within the target folder.
    #[must_use]
    pub fn mod_folder(&self, mod_path: ModPathRef<'_>) -> PathBuf {
        mod_path
            .mod_names()
            .map(|mod_name: ModNameRef<'_>| self.mod_ident(mod_name.value()))
            .map(|ident: String| self.mod_file_name(ident.as_str()).to_string())
            .collect()
    }

    /// Gets the folder of the `type_dec` in the `mod_folder`.
    ///
    /// # Note
    /// - An enum & a service are one file in the `mod_folder`, so they have no folder.
    #[must_use]
    pub fn type_dec_folder(&self, mod_folder: &Path, type_dec: &TypeDec) -> Option<PathBuf> {
        if matches!(type_dec, TypeDec::Enum(_) | TypeDec::Service(_)) {
            return None;
        }
        Some(mod_folder.join(self.type_dec_file_name(type_dec)))
    }

    /// Gets the path of the files of the `type_dec` in the `mod_folder`.
    ///
    /// # Note
    /// - The path is the folder of the type, or the file of an enum or a service.
    #[must_use]
    pub fn type_dec_path(&self, mod_folder: &Path, type_dec: &TypeDec) -> PathBuf {
        match self.type_dec_folder(mod_folder, type_dec) {
            Some(folder) => folder,
            None => mod_folder.join(format!("{}.rs", self.type_dec_file_name(type_dec))),
        }
    }

    /// Gets the name of the folder of the `type_dec`, or of its file without the extension.
    fn type_dec_file_name(&self, type_dec: &TypeDec) -> String {
        let ident: String = self.type_dec_mod_ident(self.type_dec_rust_name(type_dec));
        self.mod_file_name(ident.as_str()).to_string()
    }
}
