use std::path::{Path, PathBuf};

/// The root folder of a project that is read.
///
/// # Note
/// - The folder of a project from git is in the folder with the files of its repository.
/// - So are the folders of the dependencies it has by their paths.
#[must_use]
#[derive(Clone, Eq, PartialEq, Debug)]
pub(crate) struct ProjectFolder {
    path: PathBuf,
    repository: Option<PathBuf>,
}

impl ProjectFolder {
    //! Construction

    /// Creates a new [ProjectFolder] at the `path`, in the `repository` folder if it is from git.
    pub(crate) const fn new(path: PathBuf, repository: Option<PathBuf>) -> Self {
        Self { path, repository }
    }
}

impl ProjectFolder {
    //! Properties

    /// Gets the path.
    pub(crate) fn path(&self) -> &Path {
        self.path.as_path()
    }

    /// Gets the folder with the files of the git repository it is from.
    pub(crate) fn repository(&self) -> Option<&Path> {
        self.repository.as_deref()
    }

    /// Gets the canonical form of the path, or the path itself if it has none.
    pub(crate) fn canonical_path(&self) -> PathBuf {
        canonical(self.path.as_path())
    }

    /// Checks if it is outside of the git repository it is from.
    ///
    /// # Note
    /// - A symbolic link in the repository can also be to a folder outside of it.
    pub(crate) fn is_outside_repository(&self) -> bool {
        self.repository().is_some_and(|repository: &Path| {
            !self.path.starts_with(repository)
                || self.path.exists() && !self.canonical_path().starts_with(canonical(repository))
        })
    }
}

/// Gets the canonical form of the `path`, or the path itself if it has none.
fn canonical(path: &Path) -> PathBuf {
    std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf())
}
