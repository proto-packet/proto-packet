use crate::IndexedFile;
use proto_packet_compile::{ProjectConfig, ProjectReader};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

/// A finder of the root folder of the project of a schema file.
///
/// # Note
/// - The root is the nearest folder above the schema file with a config file. (ex: `packet.yml`)
/// - Without one, it is the folder where the most of the files the schema file names are.
/// - The nearest of them is the root on a tie.
/// - A file is named by its path from the root. (ex: `a/b.pps` for `import a.b.Node;`)
/// - A schema file that names no other schema file has no root.
/// - Neither does one whose names are found in no folder.
#[derive(Copy, Clone, Debug, Default)]
pub(crate) struct RootFinder;

impl RootFinder {
    //! Find

    /// Finds the root folder of the schema file at the `path` with the `source`.
    ///
    /// # Note
    /// - The file names a schema file by an import, or by a type with a mod path.
    /// - A file being written names what it can be parsed to name.
    pub(crate) fn root(&self, path: &Path, source: &str) -> Option<PathBuf> {
        if let Some(root) = self.config_root(path) {
            return Some(root);
        }
        let file: IndexedFile =
            IndexedFile::new(Path::new(""), path.to_path_buf(), source.to_string());
        let named: BTreeSet<PathBuf> = file
            .named_mod_paths()
            .iter()
            .map(|mod_path: &String| self.mod_file_path(mod_path))
            .collect();
        self.root_of_files(path, &named)
    }

    /// Finds the nearest folder above the schema file at the `path` with a config file.
    fn config_root(&self, path: &Path) -> Option<PathBuf> {
        path.parent()?
            .ancestors()
            .find(|folder: &&Path| !ProjectConfig::file_paths(folder).is_empty())
            .map(Path::to_path_buf)
    }

    /// Finds the root folder of the schema file at the `path`.
    ///
    /// The file names the schema files at the `named` paths from the root.
    fn root_of_files(&self, path: &Path, named: &BTreeSet<PathBuf>) -> Option<PathBuf> {
        if named.is_empty() {
            return None;
        }
        let mut root: Option<(usize, &Path)> = None;
        for folder in path.parent()?.ancestors() {
            let found: usize = named
                .iter()
                .filter(|file: &&PathBuf| folder.join(file).is_file())
                .count();
            if found > root.map_or(0, |(most, _): (usize, &Path)| most) {
                root = Some((found, folder));
            }
        }
        root.map(|(_, folder): (usize, &Path)| folder.to_path_buf())
    }

    /// Gets the path from the root of the schema file with the `mod_path`. (ex: `a/b.pps`)
    fn mod_file_path(&self, mod_path: &str) -> PathBuf {
        let mut path: PathBuf = mod_path.split('.').collect();
        path.set_extension(ProjectReader::SCHEMA_EXTENSION);
        path
    }
}
