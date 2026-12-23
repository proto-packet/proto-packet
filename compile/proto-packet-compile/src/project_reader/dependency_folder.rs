use crate::{
    CompileError, DependencyConfig, DependencyFrom, GitDependency, ProjectFolder, ProjectReader,
    normalize_path,
};
use std::path::{Path, PathBuf};

impl ProjectReader {
    //! Dependency Folder

    /// Gets the root folder of the `dependency` that the config file at the `config_path` lists.
    ///
    /// # Note
    /// - A dependency from git is fetched first, if it isn't yet.
    /// - The last of the folders `above` is the folder of the config file.
    pub(crate) fn dependency_folder(
        &self,
        config_path: &Path,
        dependency: &DependencyConfig,
        above: &[ProjectFolder],
    ) -> Result<ProjectFolder, CompileError> {
        let folder: ProjectFolder = match dependency.from() {
            DependencyFrom::Path(path) => self.path_folder(path, above.last()),
            DependencyFrom::Git(git) => self.git_folder(config_path, dependency, git)?,
        };
        if folder.is_outside_repository() {
            return Err(CompileError::DependencyOutsideRepository {
                path: config_path.to_path_buf(),
                mount: dependency.mount().clone(),
            });
        }
        if !folder.path().is_dir() {
            return Err(CompileError::MissingDependency {
                path: config_path.to_path_buf(),
                mount: dependency.mount().clone(),
                folder: folder.path().to_path_buf(),
            });
        }
        self.check_dependency_loop(config_path, &folder, above)?;
        self.check_dependency_overlap(config_path, dependency, &folder, above)?;
        Ok(folder)
    }

    /// Gets the folder of a dependency at the `path` from the `project` folder.
    fn path_folder(&self, path: &Path, project: Option<&ProjectFolder>) -> ProjectFolder {
        let root: &Path = project.map_or(Path::new(""), ProjectFolder::path);
        let repository: Option<PathBuf> = project
            .and_then(ProjectFolder::repository)
            .map(Path::to_path_buf);
        ProjectFolder::new(normalize_path(root.join(path).as_path()), repository)
    }

    /// Gets the folder of the `dependency` from the `git` repository, which is fetched.
    fn git_folder(
        &self,
        config_path: &Path,
        dependency: &DependencyConfig,
        git: &GitDependency,
    ) -> Result<ProjectFolder, CompileError> {
        let repository: PathBuf = if self.is_fetching() {
            self.git_cache().fetch(git).map_err(|message: String| {
                CompileError::FetchDependency {
                    path: config_path.to_path_buf(),
                    mount: dependency.mount().clone(),
                    message,
                }
            })?
        } else {
            self.git_cache().cached_folder(git).ok_or_else(|| {
                CompileError::DependencyNotFetched {
                    path: config_path.to_path_buf(),
                    mount: dependency.mount().clone(),
                    folder: self.git_cache().version_folder(git).ok(),
                }
            })?
        };
        let path: PathBuf = normalize_path(repository.join(git.root()).as_path());
        Ok(ProjectFolder::new(path, Some(repository)))
    }

    /// Checks that the `folder` of a dependency isn't one of the folders `above`.
    ///
    /// # Note
    /// - A project in its own dependencies would never end.
    fn check_dependency_loop(
        &self,
        config_path: &Path,
        folder: &ProjectFolder,
        above: &[ProjectFolder],
    ) -> Result<(), CompileError> {
        let found: PathBuf = folder.canonical_path();
        let Some(start) = above
            .iter()
            .position(|other: &ProjectFolder| other.canonical_path() == found)
        else {
            return Ok(());
        };
        Err(CompileError::DependencyLoop {
            path: config_path.to_path_buf(),
            folders: above[start..]
                .iter()
                .chain([folder])
                .map(|folder: &ProjectFolder| folder.path().to_path_buf())
                .collect(),
        })
    }

    /// Checks that the `folder` of the `dependency` is apart from the last of the folders `above`.
    ///
    /// # Note
    /// - A schema file in both folders would be in both projects.
    fn check_dependency_overlap(
        &self,
        config_path: &Path,
        dependency: &DependencyConfig,
        folder: &ProjectFolder,
        above: &[ProjectFolder],
    ) -> Result<(), CompileError> {
        let found: PathBuf = folder.canonical_path();
        let is_apart: bool = above.last().is_none_or(|project: &ProjectFolder| {
            let project: PathBuf = project.canonical_path();
            !project.starts_with(&found) && !found.starts_with(&project)
        });
        if is_apart {
            Ok(())
        } else {
            Err(CompileError::DependencyOverlap {
                path: config_path.to_path_buf(),
                mount: dependency.mount().clone(),
                folder: folder.path().to_path_buf(),
            })
        }
    }
}
