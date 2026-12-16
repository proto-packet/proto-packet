use crate::{GitVersion, normalize_path};
use std::path::{Component, Path, PathBuf};

/// A dependency from a git repository.
#[must_use]
#[derive(Clone, Eq, PartialEq, Debug)]
pub struct GitDependency {
    url: String,
    version: GitVersion,
    root: PathBuf,
}

impl GitDependency {
    //! Construction

    /// Creates a new [GitDependency] in the top folder of the repository at the `url`.
    ///
    /// # Note
    /// - A `url` without a scheme is an `https` one. (ex: `github.com/a/b`)
    ///
    /// # Errors
    /// Returns the rule that the `url` breaks.
    pub fn new(url: &str, version: GitVersion) -> Result<Self, &'static str> {
        let is_invalid = |c: char| c.is_whitespace() || c.is_control();
        if url.is_empty() || url.starts_with('-') || url.contains(is_invalid) {
            return Err("`git` must be the URL of a git repository");
        }
        if url.starts_with(['.', '/', '~']) {
            return Err("`git` must be a URL, and `path` is for a folder");
        }
        let host: &str = url.split('/').next().unwrap_or(url);
        let url: String = if host.contains(':') {
            url.to_string()
        } else {
            format!("https://{url}")
        };
        Ok(Self {
            url,
            version,
            root: PathBuf::from("."),
        })
    }

    /// Sets the path of the `root` folder of the project in the repository. Returns the dependency.
    ///
    /// # Errors
    /// Returns the rule that the `root` breaks.
    pub fn with_root(mut self, root: PathBuf) -> Result<Self, &'static str> {
        let is_inside = |component: Component<'_>| {
            matches!(component, Component::CurDir | Component::Normal(_))
        };
        if !root.components().all(is_inside) {
            return Err("`root` must be a folder in the git repository");
        }
        self.root = normalize_path(root.as_path());
        Ok(self)
    }
}

impl GitDependency {
    //! Properties

    /// Gets the URL of the repository.
    #[must_use]
    pub fn url(&self) -> &str {
        self.url.as_str()
    }

    /// Gets the version.
    pub const fn version(&self) -> &GitVersion {
        &self.version
    }

    /// Gets the path of the root folder of the project in the repository.
    #[must_use]
    pub fn root(&self) -> &Path {
        self.root.as_path()
    }
}
