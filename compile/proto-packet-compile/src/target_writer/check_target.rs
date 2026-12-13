use crate::{CompileError, TargetWriter};
use proto_packet_gen::GeneratedFile;
use std::fs::{DirEntry, File, FileType};
use std::io::{Error, ErrorKind, Read};
use std::path::{Path, PathBuf};

impl TargetWriter {
    //! Constants

    /// The most bytes of a file read to find the marker of a generated file on its first line.
    const MARKER_READ_LEN: u64 = 256;
}

impl TargetWriter {
    //! Check Target

    /// Checks that every file in the `target` folder is a generated file. Returns if it exists.
    ///
    /// # Note
    /// - So a wrong target path doesn't lose files the compiler didn't write.
    /// - A top-level file or folder with a name that starts with a `.` isn't checked.
    pub(crate) fn check_target(&self, target: &Path) -> Result<bool, CompileError> {
        match std::fs::symlink_metadata(target) {
            Ok(_) => {
                self.check_folder(target, true)?;
                Ok(true)
            }
            Err(error) if error.kind() == ErrorKind::NotFound => Ok(false),
            Err(error) => Err(CompileError::ReadFolder {
                path: target.to_path_buf(),
                error,
            }),
        }
    }

    /// Checks that every file in the `folder` and its sub-folders is a generated file.
    ///
    /// # Note
    /// - A symbolic link is not a generated file.
    /// - A dot entry is only allowed directly inside the target folder.
    fn check_folder(&self, folder: &Path, is_root: bool) -> Result<(), CompileError> {
        let read_folder = |error: Error| CompileError::ReadFolder {
            path: folder.to_path_buf(),
            error,
        };
        for entry in std::fs::read_dir(folder).map_err(read_folder)? {
            let entry: DirEntry = entry.map_err(read_folder)?;
            let path: PathBuf = entry.path();
            if entry.file_name().to_string_lossy().starts_with('.') {
                if is_root {
                    continue;
                }
                return Err(CompileError::TargetNotGenerated { path });
            }
            let file_type: FileType = entry.file_type().map_err(read_folder)?;
            if file_type.is_dir() {
                self.check_folder(path.as_path(), false)?;
            } else if !file_type.is_file() || !self.is_generated(path.as_path())? {
                return Err(CompileError::TargetNotGenerated { path });
            }
        }
        Ok(())
    }

    /// Checks if the file at the `path` has the marker of a generated file on its first line.
    fn is_generated(&self, path: &Path) -> Result<bool, CompileError> {
        let mut start: Vec<u8> = Vec::default();
        File::open(path)
            .and_then(|file: File| file.take(Self::MARKER_READ_LEN).read_to_end(&mut start))
            .map_err(|error: Error| CompileError::ReadFile {
                path: path.to_path_buf(),
                error,
            })?;
        let first_line: &[u8] = start
            .split(|byte: &u8| *byte == b'\n')
            .next()
            .unwrap_or(&[]);
        let marker: &[u8] = GeneratedFile::MARKER.as_bytes();
        Ok(first_line
            .windows(marker.len())
            .any(|window: &[u8]| window == marker))
    }
}
