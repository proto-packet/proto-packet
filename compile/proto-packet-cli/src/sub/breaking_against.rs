use crate::sub::TempFolder;
use crate::{CliError, Command};
use clerr::Report;
use proto_packet_compile::{CompileError, FileChanges, ProjectReader};
use std::io::Error;
use std::path::{Component, Path, PathBuf};
use std::process::Output;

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
        let temp: TempFolder = TempFolder::new().map_err(|error: CliError| vec![error.report()])?;
        let count: usize = self
            .write_at_ref(source, git_ref, temp.path())
            .map_err(|error: CliError| vec![error.report()])?;
        if count == 0 {
            return Ok(());
        }
        let mut changes: Vec<FileChanges> = self
            .compiler()?
            .breaking_changes(temp.path(), source, &self.checker(ignore_renames))
            .map_err(|error: CompileError| error.reports())?;
        for file in &mut changes {
            if let Some(shown) = self.path_at_ref(file.path(), temp.path(), source, git_ref) {
                file.set_path(shown);
            }
        }
        self.report_changes(changes.as_slice())
    }

    /// Gets the path that shows the schema file at the `path` in the `temp` folder at the ref.
    ///
    /// # Note
    /// - The file is shown at its path in the `source` folder, after the `git_ref`.
    /// - A file that isn't in the `temp` folder has no such path.
    fn path_at_ref(
        &self,
        path: &Path,
        temp: &Path,
        source: &Path,
        git_ref: &str,
    ) -> Option<PathBuf> {
        let relative: &Path = path.strip_prefix(temp).ok()?;
        Some(PathBuf::from(format!(
            "{git_ref}:{}",
            source.join(relative).display()
        )))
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
        let listing: Vec<u8> = self.git(
            source,
            &["ls-tree", "-r", "-z", "--end-of-options", git_ref],
        )?;
        let blobs: Vec<(String, String)> = self.schema_blobs(listing.as_slice());
        for (object, file) in &blobs {
            let bytes: Vec<u8> = self.git(source, &["cat-file", "blob", object.as_str()])?;
            self.write_schema_file(target.join(file).as_path(), bytes.as_slice())?;
        }
        Ok(blobs.len())
    }

    /// Gets the object and the path of each schema file of the `listing` of `git ls-tree -r -z`.
    fn schema_blobs(&self, listing: &[u8]) -> Vec<(String, String)> {
        let extension: String = format!(".{}", ProjectReader::SCHEMA_EXTENSION);
        listing
            .split(|byte: &u8| *byte == 0)
            .filter_map(|entry: &[u8]| {
                let entry: &str = std::str::from_utf8(entry).ok()?;
                let (info, file): (&str, &str) = entry.split_once('\t')?;
                let parts: Vec<&str> = info.split(' ').collect();
                let [mode, "blob", object] = parts.as_slice() else {
                    return None;
                };
                let is_object: bool =
                    !object.is_empty() && object.bytes().all(|byte: u8| byte.is_ascii_hexdigit());
                let is_schema: bool = *mode != "120000"
                    && is_object
                    && file.ends_with(extension.as_str())
                    && Self::is_safe_schema_path(Path::new(file));
                is_schema.then(|| (object.to_string(), file.to_string()))
            })
            .collect()
    }

    /// Checks that the `path` stays inside the temporary folder and has no dot entries.
    fn is_safe_schema_path(path: &Path) -> bool {
        let mut has_component: bool = false;
        for component in path.components() {
            match component {
                Component::Normal(name) => {
                    if name.to_str().is_none_or(|text: &str| text.starts_with('.')) {
                        return false;
                    }
                    has_component = true;
                }
                _ => return false,
            }
        }
        has_component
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
