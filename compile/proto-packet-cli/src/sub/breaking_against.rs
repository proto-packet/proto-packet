use crate::{CliError, Command};
use clerr::Report;
use proto_packet_compile::{CompileError, FileChanges, ProjectReader};
use std::io::Error;
use std::path::{Path, PathBuf};
use std::process::Output;

/// A temporary folder, which is removed when it is dropped.
struct TempFolder {
    path: PathBuf,
}

impl Drop for TempFolder {
    fn drop(&mut self) {
        let _: Result<(), Error> = std::fs::remove_dir_all(self.path.as_path());
    }
}

impl Command {
    //! Breaking Against a Git Ref

    /// Checks the project in the `source` folder for changes that break its data at the `git_ref`.
    ///
    /// # Note
    /// - The schema files of the `source` folder at the ref are written to a temporary folder.
    /// - A folder with no schema files at the ref breaks nothing.
    /// - A change in the old project is at its path after the ref. (ex: `HEAD:schema/a.pps`)
    pub(crate) fn breaking_against(
        &self,
        source: &Path,
        git_ref: &str,
        ignore_renames: bool,
    ) -> Result<(), Vec<Report>> {
        let temp: TempFolder = self
            .temp_folder()
            .map_err(|error: CliError| vec![error.report()])?;
        let count: usize = self
            .write_at_ref(source, git_ref, temp.path.as_path())
            .map_err(|error: CliError| vec![error.report()])?;
        if count == 0 {
            return Ok(());
        }
        let mut changes: Vec<FileChanges> = self
            .compiler()
            .breaking_changes(temp.path.as_path(), source, &self.checker(ignore_renames))
            .map_err(|error: CompileError| error.reports())?;
        for file in &mut changes {
            let shown: Option<PathBuf> =
                file.path()
                    .strip_prefix(temp.path.as_path())
                    .ok()
                    .map(|relative: &Path| {
                        PathBuf::from(format!("{git_ref}:{}", source.join(relative).display()))
                    });
            if let Some(shown) = shown {
                file.set_path(shown);
            }
        }
        self.report_changes(changes.as_slice())
    }

    /// Creates a new temporary folder.
    fn temp_folder(&self) -> Result<TempFolder, CliError> {
        let nanos: u128 = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |since: std::time::Duration| since.as_nanos());
        let path: PathBuf =
            std::env::temp_dir().join(format!("packet-{}-{nanos}", std::process::id()));
        std::fs::create_dir_all(path.as_path()).map_err(|error: Error| {
            CliError::WriteSchemaFile {
                path: path.clone(),
                error,
            }
        })?;
        Ok(TempFolder { path })
    }
}

impl Command {
    //! Git

    /// Writes the schema files of the `source` folder at the `git_ref` to the `target` folder.
    ///
    /// Returns the number of schema files.
    ///
    /// # Note
    /// - The files are at the same paths from the `target` folder as from the `source` folder.
    /// - A symbolic link isn't a schema file, & is left out.
    fn write_at_ref(&self, source: &Path, git_ref: &str, target: &Path) -> Result<usize, CliError> {
        let listing: Vec<u8> = self.git(source, &["ls-tree", "-r", "-z", git_ref])?;
        let blobs: Vec<(String, String)> = self.schema_blobs(listing.as_slice());
        for (object, file) in &blobs {
            let bytes: Vec<u8> = self.git(source, &["cat-file", "blob", object.as_str()])?;
            self.write_schema_file(target.join(file).as_path(), bytes.as_slice())?;
        }
        Ok(blobs.len())
    }

    /// Gets the object & the path of each schema file of the `listing` of `git ls-tree -r -z`.
    fn schema_blobs(&self, listing: &[u8]) -> Vec<(String, String)> {
        let extension: String = format!(".{}", ProjectReader::SCHEMA_EXTENSION);
        listing
            .split(|byte: &u8| *byte == 0)
            .filter_map(|entry: &[u8]| {
                let entry: String = String::from_utf8_lossy(entry).into_owned();
                let (info, file): (&str, &str) = entry.split_once('\t')?;
                let parts: Vec<&str> = info.split(' ').collect();
                let [mode, "blob", object] = parts.as_slice() else {
                    return None;
                };
                let is_schema: bool = *mode != "120000" && file.ends_with(extension.as_str());
                is_schema.then(|| (object.to_string(), file.to_string()))
            })
            .collect()
    }

    /// Writes the `bytes` of the schema file at the `path`, with the folders it is in.
    fn write_schema_file(&self, path: &Path, bytes: &[u8]) -> Result<(), CliError> {
        let write = |error: Error| CliError::WriteSchemaFile {
            path: path.to_path_buf(),
            error,
        };
        if let Some(folder) = path.parent() {
            std::fs::create_dir_all(folder).map_err(write)?;
        }
        std::fs::write(path, bytes).map_err(write)
    }

    /// Runs git with the `args` in the `folder`. Returns what it wrote to its output.
    fn git(&self, folder: &Path, args: &[&str]) -> Result<Vec<u8>, CliError> {
        let failed = |message: String| CliError::Git {
            command: args.join(" "),
            message,
        };
        let output: Output = std::process::Command::new("git")
            .arg("-C")
            .arg(folder)
            .args(args)
            .output()
            .map_err(|error: Error| failed(error.to_string()))?;
        if output.status.success() {
            Ok(output.stdout)
        } else {
            Err(failed(
                String::from_utf8_lossy(&output.stderr).trim().to_string(),
            ))
        }
    }
}
