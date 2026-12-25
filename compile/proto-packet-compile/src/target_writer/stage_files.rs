use crate::{CompileError, TargetWriter};
use proto_packet_gen::GeneratedFile;
use rayon::prelude::{IntoParallelRefIterator, ParallelIterator};
use std::collections::BTreeSet;
use std::fs::Metadata;
use std::io::{Error, ErrorKind};
use std::path::{Component, Path, PathBuf};

impl TargetWriter {
    //! Stage Files

    /// Writes the `files` to the `staging` folder, where the `target` folder has the earlier files.
    ///
    /// # Note
    /// - Every generated file path is checked before any folder or file is written.
    /// - Each folder is created once, and then the files are written in parallel.
    pub(crate) fn stage_files(
        &self,
        target: &Path,
        staging: &Path,
        files: &[GeneratedFile],
    ) -> Result<(), CompileError> {
        self.check_file_paths(files)?;
        self.create_folders(staging, files)?;
        files
            .par_iter()
            .try_for_each(|file: &GeneratedFile| self.stage_file(target, staging, file))
    }

    /// Checks that every generated file path stays inside the staging folder.
    fn check_file_paths(&self, files: &[GeneratedFile]) -> Result<(), CompileError> {
        for file in files {
            let path: &Path = file.path();
            let mut has_component: bool = false;
            for component in path.components() {
                match component {
                    Component::Normal(_) => has_component = true,
                    _ => {
                        return Err(CompileError::WriteFile {
                            path: path.to_path_buf(),
                            error: Error::new(
                                ErrorKind::InvalidInput,
                                "the generated file path must stay within the target folder",
                            ),
                        });
                    }
                }
            }
            if !has_component {
                return Err(CompileError::WriteFile {
                    path: path.to_path_buf(),
                    error: Error::new(ErrorKind::InvalidInput, "the generated file path is empty"),
                });
            }
        }
        Ok(())
    }

    /// Creates each folder of the `files` inside the `staging` folder.
    fn create_folders(&self, staging: &Path, files: &[GeneratedFile]) -> Result<(), CompileError> {
        let mut folders: BTreeSet<PathBuf> = BTreeSet::default();
        for file in files {
            if let Some(folder) = file.path().parent()
                && !folder.as_os_str().is_empty()
            {
                folders.insert(staging.join(folder));
            }
        }
        for folder in folders {
            std::fs::create_dir_all(folder.as_path()).map_err(|error: Error| {
                CompileError::WriteFile {
                    path: folder,
                    error,
                }
            })?;
        }
        Ok(())
    }

    /// Writes the `file` to the `staging` folder, where the `target` folder has the earlier files.
    ///
    /// # Note
    /// - An earlier file with the same content is linked instead, so it keeps its modified time.
    /// - The file is written if it can't be linked.
    fn stage_file(
        &self,
        target: &Path,
        staging: &Path,
        file: &GeneratedFile,
    ) -> Result<(), CompileError> {
        let path: PathBuf = staging.join(file.path());
        let earlier: PathBuf = target.join(file.path());
        if self.is_unchanged(earlier.as_path(), file.content())
            && std::fs::hard_link(earlier.as_path(), path.as_path()).is_ok()
        {
            return Ok(());
        }
        std::fs::write(path.as_path(), file.content())
            .map_err(|error: Error| CompileError::WriteFile { path, error })
    }

    /// Checks if the file at the `earlier` path has the `content`.
    ///
    /// # Note
    /// - A file that can't be read has changed, so it is written again.
    pub(crate) fn is_unchanged(&self, earlier: &Path, content: &str) -> bool {
        std::fs::metadata(earlier).is_ok_and(|metadata: Metadata| {
            metadata.is_file() && metadata.len() == content.len() as u64
        }) && std::fs::read(earlier).is_ok_and(|bytes: Vec<u8>| bytes == content.as_bytes())
    }
}
