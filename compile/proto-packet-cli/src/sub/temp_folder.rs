use crate::CliError;
use std::fs::DirBuilder;
use std::io::{Error, ErrorKind};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

/// A counter for unique temporary folder names within the process.
static NEXT_TEMP_ID: AtomicU64 = AtomicU64::new(0);

/// The most attempts to pick a fresh temporary folder name on collisions.
const MAX_ATTEMPTS: usize = 1024;

/// A temporary folder, which is removed when it is dropped.
#[must_use]
#[derive(Debug)]
pub(crate) struct TempFolder {
    path: PathBuf,
}

impl TempFolder {
    //! Construction

    /// Creates a new private temporary folder exclusively.
    ///
    /// # Errors
    /// Returns an error if the folder can't be created.
    pub(crate) fn new() -> Result<Self, CliError> {
        let mut builder: DirBuilder = DirBuilder::new();
        #[cfg(unix)]
        {
            use std::os::unix::fs::DirBuilderExt;
            builder.mode(0o700);
        }
        let temp_dir: PathBuf = std::env::temp_dir();
        let pid: u32 = std::process::id();
        for attempt in 0..MAX_ATTEMPTS {
            let nanos: u128 = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(0, |since: std::time::Duration| since.as_nanos());
            let id: u64 = NEXT_TEMP_ID.fetch_add(1, Ordering::Relaxed);
            let path: PathBuf = temp_dir.join(format!("packet-{pid}-{nanos}-{id}"));
            match builder.create(path.as_path()) {
                Ok(()) => return Ok(Self { path }),
                Err(error)
                    if error.kind() == ErrorKind::AlreadyExists && attempt + 1 < MAX_ATTEMPTS =>
                {
                    continue;
                }
                Err(error) => {
                    return Err(CliError::CreateTempFolder { path, error });
                }
            }
        }
        unreachable!()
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
