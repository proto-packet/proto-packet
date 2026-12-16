use crate::{
    CompileError, DependencyConfig, DependencySource, ProjectConfig, ProjectReader, ProjectSource,
    SchemaSource, normalize_path,
};
use std::path::{Path, PathBuf};

impl ProjectReader {
    //! Read Project

    /// Reads the project in the `source` folder with its dependencies.
    ///
    /// # Note
    /// - The config file in the folder lists the dependencies. (see [ProjectConfig])
    /// - Each dependency is a project, so its own config file lists its own dependencies.
    pub fn read_project(&self, source: &Path) -> Result<ProjectSource, CompileError> {
        self.read_project_below(source, &mut Vec::default())
    }

    /// Reads the project in the `folder`, which the projects in the folders `above` depend on.
    fn read_project_below(
        &self,
        folder: &Path,
        above: &mut Vec<PathBuf>,
    ) -> Result<ProjectSource, CompileError> {
        let schema_sources: Vec<SchemaSource> = self.read_schema_sources(folder)?;
        let project: ProjectSource = ProjectSource::from(schema_sources);
        let Some((config_path, config)) = self.read_config(folder)? else {
            return Ok(project);
        };
        above.push(folder.to_path_buf());
        let dependencies: Vec<DependencySource> = config
            .dependencies()
            .iter()
            .map(|dependency: &DependencyConfig| {
                self.read_dependency(config_path.as_path(), dependency, above)
            })
            .collect::<Result<Vec<DependencySource>, CompileError>>()?;
        above.pop();
        Ok(project.with_dependencies(config_path, dependencies))
    }

    /// Reads the `dependency` that the config file at the `config_path` lists.
    ///
    /// # Note
    /// - The last of the folders `above` is the folder of the config file.
    fn read_dependency(
        &self,
        config_path: &Path,
        dependency: &DependencyConfig,
        above: &mut Vec<PathBuf>,
    ) -> Result<DependencySource, CompileError> {
        let folder: PathBuf = self.dependency_folder(config_path, dependency);
        if !folder.is_dir() {
            return Err(CompileError::MissingDependency {
                path: config_path.to_path_buf(),
                mount: dependency.mount().clone(),
                folder,
            });
        }
        self.check_dependency_folder(config_path, dependency, folder.as_path(), above)?;
        let project: ProjectSource = self.read_project_below(folder.as_path(), above)?;
        Ok(DependencySource::new(dependency.mount().clone(), project))
    }

    /// Gets the root folder of the `dependency` that the config file at the `config_path` lists.
    pub fn dependency_folder(&self, config_path: &Path, dependency: &DependencyConfig) -> PathBuf {
        let folder: &Path = config_path.parent().unwrap_or(Path::new(""));
        normalize_path(folder.join(dependency.path()).as_path())
    }

    /// Checks that the `folder` of the `dependency` is apart from the folders `above`.
    ///
    /// # Note
    /// - A project in its own dependencies would never end.
    /// - A schema file in both folders would be in both projects.
    fn check_dependency_folder(
        &self,
        config_path: &Path,
        dependency: &DependencyConfig,
        folder: &Path,
        above: &[PathBuf],
    ) -> Result<(), CompileError> {
        let found: PathBuf = self.canonical(folder);
        let start: Option<usize> = above
            .iter()
            .position(|other: &PathBuf| self.canonical(other) == found);
        if let Some(start) = start {
            let mut folders: Vec<PathBuf> = above[start..].to_vec();
            folders.push(folder.to_path_buf());
            return Err(CompileError::DependencyLoop {
                path: config_path.to_path_buf(),
                folders,
            });
        }
        let project: Option<PathBuf> = above.last().map(|last: &PathBuf| self.canonical(last));
        if project.is_some_and(|project: PathBuf| {
            project.starts_with(&found) || found.starts_with(&project)
        }) {
            return Err(CompileError::DependencyOverlap {
                path: config_path.to_path_buf(),
                mount: dependency.mount().clone(),
                folder: folder.to_path_buf(),
            });
        }
        Ok(())
    }

    /// Gets the canonical form of the `path`, or the path itself if it has none.
    fn canonical(&self, path: &Path) -> PathBuf {
        std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf())
    }
}

impl ProjectReader {
    //! Read Config

    /// Reads the config file in the `source` folder, if it has one. Returns its path and its config.
    pub fn read_config(
        &self,
        source: &Path,
    ) -> Result<Option<(PathBuf, ProjectConfig)>, CompileError> {
        let mut paths = ProjectConfig::file_paths(source).into_iter();
        let Some(path) = paths.next() else {
            return Ok(None);
        };
        if let Some(path) = paths.next() {
            return Err(CompileError::DuplicateConfig { path });
        }
        let text: String =
            self.read_text(path.as_path())
                .map_err(|error| CompileError::ReadConfig {
                    path: path.clone(),
                    error,
                })?;
        match ProjectConfig::from_yaml(text.as_str()) {
            Ok(config) => Ok(Some((path, config))),
            Err(error) => Err(CompileError::InvalidConfig {
                path,
                source: text,
                error: Box::new(error),
            }),
        }
    }
}
