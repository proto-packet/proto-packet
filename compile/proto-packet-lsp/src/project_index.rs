use crate::{IndexedFile, RootFinder, SchemaFileChecker};
use proto_packet_compile::ProjectReader;
use proto_packet_parse::TypeDecTree;
use std::collections::{BTreeSet, HashMap};
use std::path::{Path, PathBuf};

/// The schema files of a project, parsed, with the names they use.
///
/// # Note
/// - An open schema file is read with its text in the editor, & any other with its file.
/// - A schema file is parsed with what has no errors, so a file being written still has names.
#[derive(Clone, Debug)]
pub(crate) struct ProjectIndex {
    root: PathBuf,
    files: Vec<IndexedFile>,
}

impl ProjectIndex {
    //! Construction

    /// Creates the [ProjectIndex] of the project of the schema file at the `path`.
    ///
    /// The `sources` are the open schema files.
    ///
    /// # Note
    /// - The root is the folder with the most of the files the file names. (see [RootFinder])
    /// - A file that names none is in the project of the nearest open file whose root holds it.
    /// - Without such a file, it is alone in its folder.
    pub(crate) fn new(path: &Path, sources: &HashMap<PathBuf, &str>) -> Self {
        let root: PathBuf = Self::find_root(path, sources)
            .or_else(|| path.parent().map(Path::to_path_buf))
            .unwrap_or_default();
        let mut paths: Vec<PathBuf> = ProjectReader::new(SchemaFileChecker::config_mods())
            .schema_file_paths(root.as_path())
            .unwrap_or_default();
        if !paths.iter().any(|other: &PathBuf| other == path) {
            paths.push(path.to_path_buf());
        }
        let files: Vec<IndexedFile> = paths
            .into_iter()
            .filter_map(|file: PathBuf| {
                let source: String = read_source(file.as_path(), sources)?;
                Some(IndexedFile::new(root.as_path(), file, source))
            })
            .collect();
        Self { root, files }
    }

    /// Finds the root of the schema file at the `path`.
    fn find_root(path: &Path, sources: &HashMap<PathBuf, &str>) -> Option<PathBuf> {
        let own: String = read_source(path, sources)?;
        if let Some(root) = root_of(path, own.as_str()) {
            return Some(root);
        }
        sources
            .iter()
            .filter(|(other, _): &(&PathBuf, &&str)| other.as_path() != path)
            .filter_map(|(other, source): (&PathBuf, &&str)| root_of(other, source))
            .filter(|root: &PathBuf| path.starts_with(root))
            .max_by_key(|root: &PathBuf| root.components().count())
    }
}

impl ProjectIndex {
    //! Files

    /// Gets the root folder.
    pub(crate) fn root(&self) -> &Path {
        self.root.as_path()
    }

    /// Gets the schema files.
    pub(crate) fn files(&self) -> &[IndexedFile] {
        self.files.as_slice()
    }

    /// Gets the schema file at the `path`.
    pub(crate) fn file(&self, path: &Path) -> Option<&IndexedFile> {
        self.files
            .iter()
            .find(|file: &&IndexedFile| file.path() == path)
    }

    /// Gets the schema file & the declaration of the type with the `qualified` name.
    pub(crate) fn declaration(&self, qualified: &str) -> Option<(&IndexedFile, &TypeDecTree)> {
        let (mod_path, type_name): (&str, &str) = qualified.rsplit_once('.')?;
        let file: &IndexedFile = self
            .files
            .iter()
            .find(|file: &&IndexedFile| file.mod_path() == mod_path)?;
        Some((file, file.type_dec(type_name)?))
    }
}

/// Reads the source of the schema file at the `path`, from the open `sources` or its file.
fn read_source(path: &Path, sources: &HashMap<PathBuf, &str>) -> Option<String> {
    match sources.get(path) {
        Some(source) => Some(source.to_string()),
        None => std::fs::read_to_string(path).ok(),
    }
}

/// Finds the root of the schema file at the `path` with the `source`, from the files it names.
fn root_of(path: &Path, source: &str) -> Option<PathBuf> {
    let file: IndexedFile = IndexedFile::new(Path::new(""), path.to_path_buf(), source.to_string());
    let finder: RootFinder = RootFinder;
    let files: BTreeSet<PathBuf> = file
        .named_mod_paths()
        .iter()
        .map(|mod_path: &String| finder.mod_file_path(mod_path))
        .collect();
    finder.root_of_files(path, &files)
}
