use crate::{CompileError, ProjectReader, SchemaSource};
use rayon::prelude::{IntoParallelRefIterator, ParallelIterator};
use std::ffi::OsStr;
use std::fs::{DirEntry, FileType, Metadata};
use std::io::Error;
use std::path::{Path, PathBuf};

impl ProjectReader {
    //! Read Schema Sources

    /// Reads the schema files in the `source` folder, the root of the project.
    pub fn read_schema_sources(&self, source: &Path) -> Result<Vec<SchemaSource>, CompileError> {
        let paths: Vec<PathBuf> = self.schema_file_paths(source)?;
        if paths.is_empty() {
            return Err(CompileError::NoSchemaFiles {
                path: source.to_path_buf(),
            });
        }
        self.read_schema_files(source, paths.as_slice())
    }

    /// Reads the schema file at each of the `paths` in the `source` folder, in the same order.
    ///
    /// # Note
    /// - The error is the one of the first path that has one.
    fn read_schema_files(
        &self,
        source: &Path,
        paths: &[PathBuf],
    ) -> Result<Vec<SchemaSource>, CompileError> {
        let results: Vec<Result<SchemaSource, CompileError>> = paths
            .par_iter()
            .map(|path: &PathBuf| self.read_schema_source(source, path.clone()))
            .collect();
        results.into_iter().collect()
    }
}

impl ProjectReader {
    //! Schema File Paths

    /// Gets the path of each schema file in the `folder` and its sub-folders, in order.
    pub fn schema_file_paths(&self, folder: &Path) -> Result<Vec<PathBuf>, CompileError> {
        let mut paths: Vec<PathBuf> = Vec::default();
        self.add_schema_file_paths(folder, &mut paths)?;
        paths.sort();
        Ok(paths)
    }

    /// Adds the path of each schema file in the `folder` and its sub-folders to the `paths`.
    ///
    /// # Note
    /// - A file or a folder with a name that starts with a `.` is skipped.
    fn add_schema_file_paths(
        &self,
        folder: &Path,
        paths: &mut Vec<PathBuf>,
    ) -> Result<(), CompileError> {
        let read_folder = |error: Error| CompileError::ReadFolder {
            path: folder.to_path_buf(),
            error,
        };
        for entry in std::fs::read_dir(folder).map_err(read_folder)? {
            let entry: DirEntry = entry.map_err(read_folder)?;
            if !entry.file_name().to_string_lossy().starts_with('.') {
                let file_type: FileType = entry.file_type().map_err(read_folder)?;
                self.add_entry_paths(entry.path(), file_type, paths)?;
            }
        }
        Ok(())
    }

    /// Adds the path of each schema file at the `path` of a folder entry to the `paths`.
    ///
    /// # Note
    /// - A symbolic link to a schema file is read like the file.
    /// - A symbolic link to a folder is an error, since following it could make a loop.
    /// - A broken link to a schema file is reported when the file is read.
    fn add_entry_paths(
        &self,
        path: PathBuf,
        file_type: FileType,
        paths: &mut Vec<PathBuf>,
    ) -> Result<(), CompileError> {
        if file_type.is_dir() {
            return self.add_schema_file_paths(path.as_path(), paths);
        }
        if file_type.is_symlink()
            && std::fs::metadata(path.as_path()).is_ok_and(|metadata: Metadata| metadata.is_dir())
        {
            return Err(CompileError::LinkedFolder { path });
        }
        let is_schema: bool = path.extension() == Some(OsStr::new(Self::SCHEMA_EXTENSION));
        if is_schema && (file_type.is_file() || file_type.is_symlink()) {
            paths.push(path);
        }
        Ok(())
    }
}
