use crate::CliError;
use std::io::Error;
use std::path::{Path, PathBuf};

/// A temporary folder, which is removed when it is dropped.
#[must_use]
#[derive(Debug)]
pub(crate) struct TempFolder {
    path: PathBuf,
}

impl TempFolder {
    //! Construction

    /// Creates a new temporary folder, with a name of the process & the time.
    ///
    /// # Errors
    /// Returns an error if the folder can't be created.
    pub(crate) fn new() -> Result<Self, CliError> {
        let nanos: u128 = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |since: std::time::Duration| since.as_nanos());
        let path: PathBuf =
            std::env::temp_dir().join(format!("packet-{}-{nanos}", std::process::id()));
        std::fs::create_dir_all(path.as_path()).map_err(|error: Error| {
            CliError::CreateTempFolder {
                path: path.clone(),
                error,
            }
        })?;
        Ok(Self { path })
    }
}

impl Drop for TempFolder {
    fn drop(&mut self) {
        let _: Result<(), Error> = std::fs::remove_dir_all(self.path.as_path());
    }
}

impl TempFolder {
    //! Properties

    /// Gets the path.
    pub(crate) fn path(&self) -> &Path {
        self.path.as_path()
    }
}
