use crate::CompileError;
use proto_packet_gen::{GeneratedFile, GeneratedFileQueue};
use std::collections::BTreeSet;
use std::fs::{DirEntry, Metadata, ReadDir};
use std::io::{Error, ErrorKind};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

/// A counter for unique staging folder names within the process.
static NEXT_STAGING_ID: AtomicU64 = AtomicU64::new(0);

/// A writer of generated files to a target folder.
#[must_use]
#[non_exhaustive]
#[derive(Debug, Default)]
pub struct TargetWriter;

impl TargetWriter {
    //! Write

    /// Writes each generated file of the `queue` to the `target` folder.
    ///
    /// # Note
    /// - The files replace the files of an earlier compile.
    /// - The `target` folder must not exist, or must hold only generated files.
    /// - A top-level file or folder in the `target` folder starting with `.` is kept.
    /// - The files that Python and macOS write to the `target` folder are allowed, but not kept.
    /// - The files are written to a unique staging folder next to the `target` folder first.
    /// - The staging folder then takes the place of the `target` folder.
    /// - So a failed write leaves the `target` folder as it was.
    /// - A file that didn't change keeps its modified time, so Cargo doesn't build it again.
    /// - Nothing is written if the `target` folder is up to date.
    pub fn write(&self, target: &Path, queue: &GeneratedFileQueue) -> Result<(), CompileError> {
        let target: PathBuf =
            std::fs::canonicalize(target).unwrap_or_else(|_: Error| target.to_path_buf());
        let earlier: Option<BTreeSet<PathBuf>> = self.check_target(target.as_path())?;
        let files: Vec<GeneratedFile> = std::iter::from_fn(|| queue.pop()).collect();
        // an old folder left by an earlier swap can have entries to move back
        if let Some(paths) = &earlier
            && self.is_up_to_date(target.as_path(), paths, &files)
            && !self.sibling(target.as_path(), "old")?.exists()
        {
            return Ok(());
        }
        let staging: PathBuf = self.create_staging(target.as_path())?;
        if let Err(error) = self.stage_files(target.as_path(), staging.as_path(), &files) {
            // the error of the write is the one to report
            let _: Result<(), Error> = std::fs::remove_dir_all(staging.as_path());
            return Err(error);
        }
        let result: Result<(), CompileError> = if earlier.is_some() {
            self.swap(target.as_path(), staging.as_path())
        } else {
            self.move_path(staging.as_path(), target.as_path())
        };
        if result.is_err() {
            let _: Result<(), Error> = std::fs::remove_dir_all(staging.as_path());
        }
        result
    }

    /// Creates a new unique staging folder next to the `target` folder.
    fn create_staging(&self, target: &Path) -> Result<PathBuf, CompileError> {
        let Some(name) = target.file_name() else {
            return Err(CompileError::WriteFile {
                path: target.to_path_buf(),
                error: Error::new(ErrorKind::InvalidInput, "the target folder has no name"),
            });
        };
        if let Some(parent) = target.parent()
            && !parent.as_os_str().is_empty()
        {
            std::fs::create_dir_all(parent).map_err(|error: Error| CompileError::WriteFile {
                path: parent.to_path_buf(),
                error,
            })?;
        }
        let pid: u32 = std::process::id();
        let name: String = name.to_string_lossy().into_owned();
        const MAX_ATTEMPTS: usize = 1024;
        for attempt in 0..MAX_ATTEMPTS {
            let id: u64 = NEXT_STAGING_ID.fetch_add(1, Ordering::Relaxed);
            let staging: PathBuf = target.with_file_name(format!(".{name}.packet-new-{pid}-{id}"));
            match std::fs::create_dir(staging.as_path()) {
                Ok(()) => return Ok(staging),
                Err(error)
                    if error.kind() == ErrorKind::AlreadyExists && attempt + 1 < MAX_ATTEMPTS =>
                {
                    continue;
                }
                Err(error) => {
                    return Err(CompileError::WriteFile {
                        path: staging,
                        error,
                    });
                }
            }
        }
        unreachable!()
    }

    /// Gets the path of the folder next to the `target` folder for the `purpose`.
    ///
    /// # Note
    /// - The folder of the target `src` for the purpose `old` is `.src.packet-old`.
    fn sibling(&self, target: &Path, purpose: &str) -> Result<PathBuf, CompileError> {
        match target.file_name() {
            Some(name) => {
                Ok(target.with_file_name(format!(".{}.packet-{purpose}", name.to_string_lossy())))
            }
            None => Err(CompileError::WriteFile {
                path: target.to_path_buf(),
                error: Error::new(ErrorKind::InvalidInput, "the target folder has no name"),
            }),
        }
    }
}

impl TargetWriter {
    //! Swap

    /// Swaps the `staging` folder in for the `target` folder, and removes the `target` folder.
    ///
    /// # Note
    /// - The entries of the `target` folder with a name that starts with a `.` are kept.
    /// - The `target` folder is moved back if the `staging` folder can't take its place.
    /// - An old folder left by an earlier swap is removed first, and its dot entries are kept too.
    fn swap(&self, target: &Path, staging: &Path) -> Result<(), CompileError> {
        let old: PathBuf = self.sibling(target, "old")?;
        self.remove_old(old.as_path(), target)?;
        self.move_path(target, old.as_path())?;
        if let Err(error) = self.move_path(staging, target) {
            // the error of the swap is the one to report
            let _: Result<(), Error> = std::fs::rename(old.as_path(), target);
            return Err(error);
        }
        self.remove_old(old.as_path(), target)
    }

    /// Removes the `old` folder, after moving its dot entries to the `target` folder.
    ///
    /// # Note
    /// - An `old` folder that doesn't exist is already removed.
    /// - An entry that can't be moved stays in the `old` folder, where the next swap finds it.
    fn remove_old(&self, old: &Path, target: &Path) -> Result<(), CompileError> {
        let is_folder: bool =
            std::fs::symlink_metadata(old).is_ok_and(|metadata: Metadata| metadata.is_dir());
        if is_folder {
            self.move_dot_entries(old, target)?;
        }
        self.remove_folder(old)
    }

    /// Moves each entry of the `from` folder with a name that starts with a `.` to the `to` folder.
    fn move_dot_entries(&self, from: &Path, to: &Path) -> Result<(), CompileError> {
        let read_folder = |error: Error| CompileError::ReadFolder {
            path: from.to_path_buf(),
            error,
        };
        let entries: ReadDir = std::fs::read_dir(from).map_err(read_folder)?;
        for entry in entries {
            let entry: DirEntry = entry.map_err(read_folder)?;
            if entry.file_name().to_string_lossy().starts_with('.') {
                self.move_path(entry.path().as_path(), to.join(entry.file_name()).as_path())?;
            }
        }
        Ok(())
    }

    /// Moves the file or the folder at the `from` path to the `to` path.
    fn move_path(&self, from: &Path, to: &Path) -> Result<(), CompileError> {
        std::fs::rename(from, to).map_err(|error: Error| CompileError::Move {
            path: from.to_path_buf(),
            error,
        })
    }

    /// Removes the `folder`.
    ///
    /// # Note
    /// - A `folder` that doesn't exist is already removed.
    pub(crate) fn remove_folder(&self, folder: &Path) -> Result<(), CompileError> {
        match std::fs::remove_dir_all(folder) {
            Ok(()) => Ok(()),
            Err(error) if error.kind() == ErrorKind::NotFound => Ok(()),
            Err(error) => Err(CompileError::RemoveFile {
                path: folder.to_path_buf(),
                error,
            }),
        }
    }
}
