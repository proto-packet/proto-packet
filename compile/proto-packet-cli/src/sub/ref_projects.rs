use crate::{CliError, Command};
use clerr::Report;
use proto_packet_compile::{
    CompileError, DependencyConfig, DependencyFrom, ProjectConfig, ProjectReader, normalize_path,
};
use std::collections::BTreeMap;
use std::io::Error;
use std::path::{Path, PathBuf};

/// A writer of the projects of a git repository, as they are at a ref, to a temporary folder.
///
/// # Note
/// - A project is at the same path from the temporary folder as from the root of the repository.
#[must_use]
#[derive(Debug)]
pub(crate) struct RefProjects<'a> {
    command: &'a Command,
    git_ref: &'a str,
    repository: PathBuf,
    target: &'a Path,
    written: BTreeMap<PathBuf, Option<PathBuf>>,
}

impl<'a> RefProjects<'a> {
    //! Construction

    /// Creates the [RefProjects] of the repository with the `folder`, written to the `target`.
    pub(crate) fn new(
        command: &'a Command,
        folder: &Path,
        git_ref: &'a str,
        target: &'a Path,
    ) -> Result<Self, CliError> {
        let root: Vec<u8> = command.git(folder, &["rev-parse", "--show-toplevel"])?;
        let root: String = String::from_utf8_lossy(root.as_slice()).trim().to_string();
        Ok(Self {
            command,
            git_ref,
            repository: canonical(Path::new(root.as_str())),
            target,
            written: BTreeMap::default(),
        })
    }
}

impl RefProjects<'_> {
    //! Write

    /// Writes the project in the `folder` with its dependencies. Returns the folder it is in now.
    ///
    /// # Note
    /// - A project with no schema files at the ref has no folder.
    /// - Neither does one that isn't in the repository.
    pub(crate) fn write(&mut self, folder: &Path) -> Result<Option<PathBuf>, Vec<Report>> {
        let folder: PathBuf = canonical(folder);
        let repository: &Path = self.repository.as_path();
        let Ok(path) = folder.strip_prefix(repository) else {
            return Ok(None);
        };
        if let Some(written) = self.written.get(folder.as_path()) {
            return Ok(written.clone());
        }
        let target: PathBuf = self.target.join(path);
        let count: usize = self
            .command
            .write_at_ref(repository, path, self.git_ref, target.as_path())
            .map_err(|error: CliError| vec![error.report()])?;
        let written: Option<PathBuf> = (count > 0).then(|| target.clone());
        self.written.insert(folder.clone(), written.clone());
        if written.is_none() {
            return Ok(None);
        }
        self.write_dependencies(folder.as_path(), target.as_path())?;
        Ok(written)
    }

    /// Writes the dependencies of the project in the `folder`, which is now in the `target` folder.
    ///
    /// # Note
    /// - The config file then lists the folder each dependency is in now.
    /// - A dependency the repository doesn't have at the ref stays where it is.
    /// - A dependency from git is fetched at its version, so it stays as it is.
    fn write_dependencies(&mut self, folder: &Path, target: &Path) -> Result<(), Vec<Report>> {
        let Some((path, config)) = ProjectReader::new(Vec::default())
            .read_config(target)
            .map_err(|error: CompileError| error.reports())?
        else {
            return Ok(());
        };
        let mut dependencies: Vec<DependencyConfig> = Vec::default();
        for dependency in config.dependencies() {
            let DependencyFrom::Path(path) = dependency.from() else {
                dependencies.push(dependency.clone());
                continue;
            };
            let current: PathBuf = normalize_path(folder.join(path).as_path());
            let written: PathBuf = self.write(current.as_path())?.unwrap_or(current);
            dependencies.push(dependency.clone().with_from(DependencyFrom::Path(written)));
        }
        self.write_config(path.as_path(), &config.with_dependencies(dependencies))
            .map_err(|error: CliError| vec![error.report()])
    }

    /// Writes the `config` to the config file at the `path`.
    fn write_config(&self, path: &Path, config: &ProjectConfig) -> Result<(), CliError> {
        let write = |error: Error| CliError::WriteSchemaFile {
            path: path.to_path_buf(),
            error,
        };
        let yaml: String = config
            .to_yaml()
            .map_err(|error| write(Error::other(error)))?;
        std::fs::write(path, yaml).map_err(write)
    }
}

/// Gets the canonical form of the `path`, or the path itself if it has none.
fn canonical(path: &Path) -> PathBuf {
    std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf())
}
