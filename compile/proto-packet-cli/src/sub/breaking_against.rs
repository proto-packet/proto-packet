use crate::sub::RefProjects;
use crate::{CliError, Command};
use clerr::Report;
use proto_packet_compile::{CompileError, FileChanges, ProjectConfig, ProjectReader, TempFolder};
use std::ffi::OsStr;
use std::io::Error;
use std::path::{Component, Path, PathBuf};
use std::process::Output;

impl Command {
    //! Breaking Against a Git Ref

    /// Checks the project in the `source` folder for changes that break its data at the `git_ref`.
    ///
    /// # Note
    /// - The schema files of the `source` folder at the ref are written to a temporary folder.
    /// - So are those of its dependencies that are in the same repository. (see [RefProjects])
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
        let mut projects: RefProjects<'_> = RefProjects::new(self, source, git_ref, temp.path())
            .map_err(|error: CliError| vec![error.report()])?;
        let Some(old) = projects.write(source)? else {
            return Ok(());
        };
        let mut changes: Vec<FileChanges> = self
            .compiler(None)?
            .breaking_changes(old.as_path(), source, &self.checker(ignore_renames))
            .map_err(|error: CompileError| error.reports())?;
        for file in &mut changes {
            if let Some(shown) = self.path_at_ref(file.path(), old.as_path(), source, git_ref) {
                file.set_path(shown);
            }
        }
        self.report_changes(changes.as_slice())
    }

    /// Gets the path that shows the schema file at the `path` in the `old` folder at the ref.
    ///
    /// # Note
    /// - The file is shown at its path in the `source` folder, after the `git_ref`.
    /// - A file that isn't in the `old` folder has no such path.
    fn path_at_ref(
        &self,
        path: &Path,
        old: &Path,
        source: &Path,
        git_ref: &str,
    ) -> Option<PathBuf> {
        let relative: &Path = path.strip_prefix(old).ok()?;
        Some(PathBuf::from(format!(
            "{git_ref}:{}",
            source.join(relative).display()
        )))
    }
}

impl Command {
    //! Git

    /// Writes the project in the `folder` of the `repository` at the `git_ref` to the `target`.
    ///
    /// Returns the number of schema files.
    ///
    /// # Note
    /// - The `folder` is the path from the root of the `repository`, and can be gone by now.
    /// - The files are at the same paths from the `target` folder as from the `folder`.
    /// - A symbolic link isn't a schema file, and is left out.
    pub(crate) fn write_at_ref(
        &self,
        repository: &Path,
        folder: &Path,
        git_ref: &str,
        target: &Path,
    ) -> Result<usize, CliError> {
        let mut args: Vec<&str> = vec!["ls-tree", "-r", "-z", "--end-of-options", git_ref];
        let pathspec: String = folder.display().to_string();
        if !pathspec.is_empty() {
            args.extend(["--", pathspec.as_str()]);
        }
        let listing: Vec<u8> = self.git(repository, args.as_slice())?;
        let blobs: Vec<(String, PathBuf)> = self.project_blobs(listing.as_slice(), folder);
        for (object, file) in &blobs {
            let bytes: Vec<u8> = self.git(repository, &["cat-file", "blob", object.as_str()])?;
            self.write_schema_file(target.join(file).as_path(), bytes.as_slice())?;
        }
        Ok(blobs
            .iter()
            .filter(|(_, file): &&(String, PathBuf)| self.is_schema_file(file.as_path()))
            .count())
    }

    /// Checks if the `file` has the extension of a schema file.
    fn is_schema_file(&self, file: &Path) -> bool {
        file.extension() == Some(OsStr::new(ProjectReader::SCHEMA_EXTENSION))
    }

    /// Checks if the `file` has the name of a config file, and is in the root of its project.
    fn is_config_file(&self, file: &Path) -> bool {
        ProjectConfig::FILE_NAMES
            .iter()
            .any(|name: &&str| file == Path::new(name))
    }

    /// Gets the object and the path from the `folder` of each file of its project in the `listing`.
    ///
    /// # Note
    /// - The `listing` is the output of `git ls-tree -r -z`.
    /// - The files are the schema files and the config file.
    fn project_blobs(&self, listing: &[u8], folder: &Path) -> Vec<(String, PathBuf)> {
        listing
            .split(|byte: &u8| *byte == 0)
            .filter_map(|entry: &[u8]| {
                let entry: &str = std::str::from_utf8(entry).ok()?;
                let (info, file): (&str, &str) = entry.split_once('\t')?;
                let file: &Path = Path::new(file).strip_prefix(folder).ok()?;
                let parts: Vec<&str> = info.split(' ').collect();
                let [mode, "blob", object] = parts.as_slice() else {
                    return None;
                };
                let is_object: bool =
                    !object.is_empty() && object.bytes().all(|byte: u8| byte.is_ascii_hexdigit());
                let is_listed: bool = *mode != "120000"
                    && is_object
                    && (self.is_schema_file(file) || self.is_config_file(file))
                    && Self::is_safe_path(file);
                is_listed.then(|| (object.to_string(), file.to_path_buf()))
            })
            .collect()
    }

    /// Checks that the `path` stays inside the temporary folder and has no dot entries.
    fn is_safe_path(path: &Path) -> bool {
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

    /// Creates a temporary folder.
    fn temp_folder(&self) -> Result<TempFolder, CliError> {
        let path: PathBuf = std::env::temp_dir();
        TempFolder::new_in(path.as_path())
            .map_err(|error: Error| CliError::CreateTempFolder { path, error })
    }

    /// Runs git with the `args` in the `folder`. Returns what it wrote to its output.
    pub(crate) fn git(&self, folder: &Path, args: &[&str]) -> Result<Vec<u8>, CliError> {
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
