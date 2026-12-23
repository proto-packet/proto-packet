use crate::{IndexedFile, RootFinder};
use proto_packet_compile::{DependencyConfig, GitCache, ProjectConfig, ProjectReader};
use proto_packet_parse::TypeDecTree;
use std::collections::HashMap;
use std::ffi::OsStr;
use std::fs::{FileType, Metadata};
use std::path::{Path, PathBuf};

/// The schema files of a project, parsed, with the names they use.
///
/// # Note
/// - An open schema file is read with its text in the editor, and any other with its file.
/// - A schema file is parsed with what has no errors, so a file being written still has names.
/// - The schema files of the dependencies are apart, since the project only names their types.
#[derive(Clone, Debug)]
pub(crate) struct ProjectIndex {
    root: PathBuf,
    files: Vec<IndexedFile>,
    dependency_files: Vec<IndexedFile>,
}

impl ProjectIndex {
    //! Construction

    /// Creates the [ProjectIndex] of the project in the `root` folder.
    ///
    /// The `sources` are the open schema files.
    pub(crate) fn for_root(root: PathBuf, sources: &HashMap<PathBuf, &str>) -> Self {
        let mut paths: Vec<PathBuf> = schema_file_paths(root.as_path());
        for open_path in sources.keys() {
            if open_path.starts_with(root.as_path())
                && !paths.iter().any(|existing: &PathBuf| existing == open_path)
            {
                paths.push(open_path.clone());
            }
        }
        paths.sort();
        let files: Vec<IndexedFile> = index_files(root.as_path(), paths, sources);
        let dependency_files: Vec<IndexedFile> = dependency_files(root.as_path(), sources);
        Self {
            root,
            files,
            dependency_files,
        }
    }

    /// Creates a single-file [ProjectIndex] for a non-file buffer.
    pub(crate) fn single(path: PathBuf, source: String) -> Self {
        let root: PathBuf = PathBuf::default();
        let file: IndexedFile = IndexedFile::new(root.as_path(), path, source);
        Self {
            root,
            files: vec![file],
            dependency_files: Vec::default(),
        }
    }

    /// Resolves the project root folder for the schema file at the `path`.
    pub(crate) fn resolve_root(
        path: &Path,
        sources: &HashMap<PathBuf, &str>,
        workspace_roots: &[PathBuf],
    ) -> PathBuf {
        Self::find_root(path, sources, workspace_roots)
            .or_else(|| path.parent().map(Path::to_path_buf))
            .unwrap_or_default()
    }

    /// Finds the root of the schema file at the `path`.
    fn find_root(
        path: &Path,
        sources: &HashMap<PathBuf, &str>,
        workspace_roots: &[PathBuf],
    ) -> Option<PathBuf> {
        let own: String = read_source(path, sources)?;
        if let Some(root) = RootFinder.root(path, own.as_str()) {
            return Some(root);
        }
        if let Some(root) = sources
            .iter()
            .filter(|(other, _): &(&PathBuf, &&str)| other.as_path() != path)
            .filter_map(|(other, source): (&PathBuf, &&str)| RootFinder.root(other, source))
            .filter(|root: &PathBuf| path.starts_with(root))
            .max_by_key(|root: &PathBuf| root.components().count())
        {
            return Some(root);
        }
        workspace_roots
            .iter()
            .filter(|root: &&PathBuf| path.starts_with(root))
            .max_by_key(|root: &&PathBuf| root.components().count())
            .cloned()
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

    /// Gets the schema files of the project and the dependencies it lists.
    pub(crate) fn all_files(&self) -> impl Iterator<Item = &IndexedFile> {
        self.files.iter().chain(&self.dependency_files)
    }

    /// Gets the schema file at the `path`.
    pub(crate) fn file(&self, path: &Path) -> Option<&IndexedFile> {
        self.files
            .iter()
            .find(|file: &&IndexedFile| file.path() == path)
    }

    /// Checks if a dependency declares the type with the `qualified` name.
    pub(crate) fn is_in_dependency(&self, qualified: &str) -> bool {
        qualified
            .rsplit_once('.')
            .is_some_and(|(mod_path, _): (&str, &str)| {
                self.dependency_files
                    .iter()
                    .any(|file: &IndexedFile| file.mod_path() == mod_path)
            })
    }

    /// Gets the schema file and the declaration of the type with the `qualified` name.
    ///
    /// # Note
    /// - The type can be one of a dependency.
    pub(crate) fn declaration(&self, qualified: &str) -> Option<(&IndexedFile, &TypeDecTree)> {
        let (mod_path, type_name): (&str, &str) = qualified.rsplit_once('.')?;
        let file: &IndexedFile = self
            .all_files()
            .find(|file: &&IndexedFile| file.mod_path() == mod_path)?;
        Some((file, file.type_dec(type_name)?))
    }
}

/// Indexes the schema file at each of the `paths` of the project in the `root` folder.
///
/// # Note
/// - A file that can't be read is left out.
fn index_files(
    root: &Path,
    paths: Vec<PathBuf>,
    sources: &HashMap<PathBuf, &str>,
) -> Vec<IndexedFile> {
    paths
        .into_iter()
        .filter_map(|path: PathBuf| {
            let source: String = read_source(path.as_path(), sources)?;
            Some(IndexedFile::new(root, path, source))
        })
        .collect()
}

/// Indexes the schema files of the dependencies of the project in the `root` folder.
///
/// # Note
/// - A config file that isn't valid lists no dependencies.
/// - A dependency from git that isn't fetched yet has no schema files.
/// - The dependencies of a dependency are left out, since the project can't name their types.
fn dependency_files(root: &Path, sources: &HashMap<PathBuf, &str>) -> Vec<IndexedFile> {
    let config: ProjectConfig = ProjectConfig::file_paths(root)
        .first()
        .and_then(|path: &PathBuf| read_source(path.as_path(), sources))
        .and_then(|yaml: String| ProjectConfig::from_yaml(yaml.as_str()).ok())
        .unwrap_or_default();
    let cache: GitCache = GitCache::of_user();
    config
        .dependencies()
        .iter()
        .filter_map(|dependency: &DependencyConfig| {
            Some((dependency, dependency.folder(root, &cache)?))
        })
        .flat_map(|(dependency, folder): (&DependencyConfig, PathBuf)| {
            let paths: Vec<PathBuf> = schema_file_paths(folder.as_path());
            index_files(folder.as_path(), paths, sources)
                .into_iter()
                .map(|file: IndexedFile| file.with_mount(dependency.mount()))
        })
        .collect()
}

/// Walks the `root` folder for schema files while skipping unreadable and linked folders.
fn schema_file_paths(root: &Path) -> Vec<PathBuf> {
    let mut paths: Vec<PathBuf> = Vec::default();
    collect_schema_files(root, &mut paths);
    paths.sort();
    paths
}

/// Collects schema files under the `folder` into `paths`.
fn collect_schema_files(folder: &Path, paths: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(folder) else {
        return;
    };
    for entry in entries.flatten() {
        let file_name = entry.file_name();
        if file_name.to_string_lossy().starts_with('.') {
            continue;
        }
        let Ok(file_type): Result<FileType, _> = entry.file_type() else {
            continue;
        };
        let path: PathBuf = entry.path();
        if file_type.is_dir() {
            if !is_ignored_dir(path.as_path(), file_name.to_str()) {
                collect_schema_files(path.as_path(), paths);
            }
            continue;
        }
        if file_type.is_symlink() {
            let Ok(metadata): Result<Metadata, _> = std::fs::metadata(path.as_path()) else {
                continue;
            };
            if metadata.is_dir() {
                continue;
            }
            if metadata.is_file()
                && path.extension() == Some(OsStr::new(ProjectReader::SCHEMA_EXTENSION))
            {
                paths.push(path);
            }
            continue;
        }
        if file_type.is_file()
            && path.extension() == Some(OsStr::new(ProjectReader::SCHEMA_EXTENSION))
        {
            paths.push(path);
        }
    }
}

/// Checks if the folder is a build output or dependency directory to skip.
fn is_ignored_dir(path: &Path, name: Option<&str>) -> bool {
    match name {
        Some("node_modules") => true,
        Some("target") => path.join("CACHEDIR.TAG").is_file(),
        _ => false,
    }
}

/// Reads the source of the schema file at the `path`, from the open `sources` or its file.
fn read_source(path: &Path, sources: &HashMap<PathBuf, &str>) -> Option<String> {
    match sources.get(path) {
        Some(source) => Some(source.to_string()),
        None => std::fs::read_to_string(path).ok(),
    }
}
