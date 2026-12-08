use crate::mod_folder;
use crate::typescript::{Dialect, ScriptGenerator};
use proto_packet_tree::{ModNameRef, ModPathRef};
use std::path::PathBuf;

impl ScriptGenerator {
    //! File Paths

    /// Gets the paths of the files of the schema file with the `mod_path`, in the target folder.
    ///
    /// # Note
    /// - A schema file is a code file with its mod path as folders. (ex: `a/b.ts` for `a.b`)
    /// - In JavaScript, it also has a declaration file of its types. (ex: `a/b.d.ts`)
    pub(crate) fn file_paths(&self, mod_path: ModPathRef<'_>) -> Vec<PathBuf> {
        let mut paths: Vec<PathBuf> = vec![self.code_path(mod_path)];
        if self.dialect() == Dialect::JavaScript {
            paths.push(self.declaration_path(mod_path));
        }
        paths
    }

    /// Gets the path of the code file of the schema file with the `mod_path`.
    pub(crate) fn code_path(&self, mod_path: ModPathRef<'_>) -> PathBuf {
        self.file_path(mod_path, self.dialect().extension())
    }

    /// Gets the path of the declaration file of the schema file with the `mod_path`.
    pub(crate) fn declaration_path(&self, mod_path: ModPathRef<'_>) -> PathBuf {
        self.file_path(mod_path, "d.ts")
    }

    /// Gets the path of the file of the schema file with the `mod_path` & the `extension`.
    fn file_path(&self, mod_path: ModPathRef<'_>, extension: &str) -> PathBuf {
        let mut path: PathBuf = mod_folder(mod_path, |mod_name: ModNameRef<'_>| mod_name.value());
        path.set_extension(extension);
        path
    }

    /// Gets the relative path of the code file of the schema file `to`, imported from `from`.
    ///
    /// # Note
    /// - The path starts with `./` or `../`, & ends with the extension of the code files.
    pub(crate) fn import_path(&self, from: ModPathRef<'_>, to: ModPathRef<'_>) -> String {
        let from: Vec<&str> = from
            .mod_names()
            .map(|name: ModNameRef<'_>| name.value())
            .collect();
        let to: Vec<&str> = to
            .mod_names()
            .map(|name: ModNameRef<'_>| name.value())
            .collect();
        let from_folder: &[&str] = &from[..from.len() - 1];
        let shared: usize = from_folder
            .iter()
            .zip(to.iter())
            .take_while(|(a, b): &(&&str, &&str)| a == b)
            .count()
            .min(to.len() - 1);
        let mut path: String = if shared == from_folder.len() {
            "./".to_string()
        } else {
            "../".repeat(from_folder.len() - shared)
        };
        path.push_str(to[shared..].join("/").as_str());
        path.push('.');
        path.push_str(self.dialect().extension());
        path
    }
}
