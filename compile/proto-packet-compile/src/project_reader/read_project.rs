use crate::{
    CompileError, DependencyConfig, DependencySource, ProjectConfig, ProjectFolder, ProjectReader,
    ProjectSource, SchemaSource,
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
        let folder: ProjectFolder = ProjectFolder::new(source.to_path_buf(), None);
        self.read_project_below(folder, &mut Vec::default())
    }

    /// Reads the project in the `folder`, which the projects in the folders `above` depend on.
    fn read_project_below(
        &self,
        folder: ProjectFolder,
        above: &mut Vec<ProjectFolder>,
    ) -> Result<ProjectSource, CompileError> {
        let schema_sources: Vec<SchemaSource> = self.read_schema_sources(folder.path())?;
        let project: ProjectSource = ProjectSource::from(schema_sources);
        let Some((config_path, config)) = self.read_config(folder.path())? else {
            return Ok(project);
        };
        above.push(folder);
        let dependencies: Vec<DependencySource> = config
            .dependencies()
            .iter()
            .map(|dependency: &DependencyConfig| {
                self.read_dependency(config_path.as_path(), dependency, above)
            })
            .collect::<Result<Vec<DependencySource>, CompileError>>()?;
        above.pop();
        Ok(project
            .with_packages(config.packages().clone())
            .with_dependencies(config_path, dependencies))
    }

    /// Reads the `dependency` that the config file at the `config_path` lists.
    ///
    /// # Note
    /// - The last of the folders `above` is the folder of the config file.
    fn read_dependency(
        &self,
        config_path: &Path,
        dependency: &DependencyConfig,
        above: &mut Vec<ProjectFolder>,
    ) -> Result<DependencySource, CompileError> {
        let folder: ProjectFolder =
            self.dependency_folder(config_path, dependency, above.as_slice())?;
        let project: ProjectSource = self.read_project_below(folder, above)?;
        Ok(DependencySource::new(dependency.mount().clone(), project))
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
