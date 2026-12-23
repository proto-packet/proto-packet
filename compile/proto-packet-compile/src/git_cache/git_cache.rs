use crate::{GitDependency, GitVersion};
use std::ffi::OsString;
use std::path::PathBuf;

/// The folder with the files of the git repositories that dependencies are from.
///
/// # Note
/// - The files of a version are fetched once, since a version doesn't change.
/// - It is the `git` folder in `PACKET_HOME`, which is `.packet` in the home folder by default.
#[must_use]
#[derive(Clone, Eq, PartialEq, Debug)]
pub struct GitCache {
    folder: Option<PathBuf>,
}

impl GitCache {
    //! Constants

    /// The environment variable with the folder that holds the cache.
    pub const HOME_VARIABLE: &'static str = "PACKET_HOME";
}

impl GitCache {
    //! Construction

    /// Creates the [GitCache] of the user.
    ///
    /// # Note
    /// - It has no folder for a user without a home folder, and then nothing can be fetched.
    pub fn of_user() -> Self {
        let home: Option<PathBuf> = std::env::var_os(Self::HOME_VARIABLE)
            .filter(|home: &OsString| !home.is_empty())
            .map(PathBuf::from)
            .or_else(|| std::env::home_dir().map(|home: PathBuf| home.join(".packet")));
        Self {
            folder: home.and_then(|home: PathBuf| std::path::absolute(home.join("git")).ok()),
        }
    }
}

impl GitCache {
    //! Folders

    /// Gets the folder of the cache.
    ///
    /// # Errors
    /// Returns the message of why there is none.
    pub(crate) fn folder(&self) -> Result<PathBuf, String> {
        self.folder.clone().ok_or_else(|| {
            format!(
                "there is no home folder, so `{}` must be set",
                Self::HOME_VARIABLE
            )
        })
    }

    /// Gets the folder with the files of the repository of the `dependency`, if they are fetched.
    #[must_use]
    pub fn cached_folder(&self, dependency: &GitDependency) -> Option<PathBuf> {
        self.version_folder(dependency)
            .ok()
            .filter(|folder: &PathBuf| folder.is_dir())
    }

    /// Gets the folder that the files of the repository of the `dependency` are fetched to.
    ///
    /// # Errors
    /// Returns the message of why there is none.
    pub(crate) fn version_folder(&self, dependency: &GitDependency) -> Result<PathBuf, String> {
        let version: String = match dependency.version() {
            GitVersion::Tag(tag) => format!("tag-{}", self.escape(tag)),
            GitVersion::Rev(rev) => format!("rev-{rev}"),
        };
        Ok(self
            .folder()?
            .join(self.escape(dependency.url()))
            .join(version))
    }

    /// Escapes the `text` to the name of a folder. (ex: `a/B` is `a%2f%42`)
    ///
    /// # Note
    /// - No two texts have the same name, also on a file system that ignores case.
    fn escape(&self, text: &str) -> String {
        text.bytes()
            .map(|byte: u8| match byte {
                b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' => char::from(byte).to_string(),
                _ => format!("%{byte:02x}"),
            })
            .collect()
    }
}
