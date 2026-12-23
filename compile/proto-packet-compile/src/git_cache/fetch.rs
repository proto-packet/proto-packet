use crate::{GitCache, GitDependency, ProjectConfig, ProjectReader, TempFolder};
use std::borrow::Cow;
use std::ffi::{OsStr, OsString};
use std::fs::File;
use std::io::Error;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

/// The variables that point git at another repository. (ex: when a git hook runs the compiler)
const REPOSITORY_VARIABLES: [&str; 9] = [
    "GIT_ALTERNATE_OBJECT_DIRECTORIES",
    "GIT_COMMON_DIR",
    "GIT_DIR",
    "GIT_INDEX_FILE",
    "GIT_NAMESPACE",
    "GIT_OBJECT_DIRECTORY",
    "GIT_PREFIX",
    "GIT_SHALLOW_FILE",
    "GIT_WORK_TREE",
];

/// The variable with the protocols that git can use.
const PROTOCOLS_VARIABLE: &str = "GIT_ALLOW_PROTOCOL";

/// The protocols of git itself, and not of the helper programs a URL can name. (ex: `ext::`)
const PROTOCOLS: &str = "file:git:http:https:ssh";

/// The mode of a symbolic link in a git listing.
const LINK_MODE: &[u8] = b"120000";

impl GitCache {
    //! Fetch

    /// Fetches the files of the repository of the `dependency`, unless they are fetched already.
    ///
    /// Returns the folder with the files.
    ///
    /// # Note
    /// - The git of the user is run, so it has the logins of the user.
    /// - The files are moved to the folder at the end, so the folder always has all of them.
    ///
    /// # Errors
    /// Returns the message of why they can't be fetched.
    pub(crate) fn fetch(&self, dependency: &GitDependency) -> Result<PathBuf, String> {
        let target: PathBuf = self.version_folder(dependency)?;
        if target.is_dir() {
            return Ok(target);
        }
        let temp: TempFolder = self.temp_folder()?;
        let repository: PathBuf = temp.path().join("repository");
        let files: PathBuf = temp.path().join("files");
        self.fetch_repository(dependency, repository.as_path())?;
        self.write_files(repository.as_path(), files.as_path())?;
        self.move_files(files.as_path(), target.as_path())?;
        Ok(target)
    }

    /// Creates a temporary folder in the folder of the cache, which its files can be moved from.
    fn temp_folder(&self) -> Result<TempFolder, String> {
        let folder: PathBuf = self.folder()?;
        std::fs::create_dir_all(folder.as_path())
            .and_then(|()| TempFolder::new_in(folder.as_path()))
            .map_err(|error| format!("{}: {error}", folder.display()))
    }

    /// Fetches the version of the `dependency` to a new `repository`, without its history.
    fn fetch_repository(
        &self,
        dependency: &GitDependency,
        repository: &Path,
    ) -> Result<(), String> {
        let version: String = dependency.version().remote_ref();
        self.git(
            Command::new("git")
                .args(["init", "--quiet", "--bare", "--template="])
                .arg(repository),
        )?;
        self.git(
            self.repository_command(repository)
                .args(["fetch", "--quiet", "--depth=1", "--no-tags"])
                .args(["--end-of-options", dependency.url(), version.as_str()]),
        )?;
        Ok(())
    }

    /// Writes the files of the version that the `repository` fetched to the `files` folder.
    ///
    /// # Note
    /// - Only the files of projects are written, since a repository can have many others.
    /// - No hook is run, since the index is written without a checkout.
    fn write_files(&self, repository: &Path, files: &Path) -> Result<(), String> {
        let failed = |error: Error| format!("{}: {error}", files.display());
        std::fs::create_dir(files).map_err(failed)?;
        self.git(
            self.repository_command(repository)
                .args(["read-tree", "FETCH_HEAD"]),
        )?;
        let listing: Vec<u8> = self.git(
            self.repository_command(repository)
                .args(["ls-files", "--stage", "-z"]),
        )?;
        let names: PathBuf = repository.join("names");
        std::fs::write(names.as_path(), self.project_files(listing.as_slice())).map_err(failed)?;
        self.git(
            self.repository_command(repository)
                .arg(self.option("--work-tree=", files))
                .args(["checkout-index", "--quiet", "-z", "--stdin"])
                .stdin(Stdio::from(File::open(names).map_err(failed)?)),
        )?;
        Ok(())
    }

    /// Gets the name of each file of a project in the `listing`, with a zero byte after each.
    ///
    /// # Note
    /// - The `listing` is the output of `git ls-files --stage -z`.
    /// - The files are the schema files, the config files and the symbolic links.
    /// - A link is written so it is the same error as in a project that isn't from git.
    fn project_files(&self, listing: &[u8]) -> Vec<u8> {
        let mut names: Vec<u8> = Vec::default();
        for entry in listing.split_inclusive(|byte: &u8| *byte == 0) {
            let Some(tab) = entry.iter().position(|byte: &u8| *byte == b'\t') else {
                continue;
            };
            let name: &[u8] = &entry[tab + 1..];
            if entry.starts_with(LINK_MODE) || self.is_project_file(name) {
                names.extend_from_slice(name);
            }
        }
        names
    }

    /// Checks if the file with the `name` is a schema file or a config file.
    ///
    /// # Note
    /// - The `name` is a path with a zero byte at the end.
    fn is_project_file(&self, name: &[u8]) -> bool {
        let name: Cow<'_, str> = String::from_utf8_lossy(name);
        let path: &Path = Path::new(name.trim_end_matches('\0'));
        let is_schema_file: bool = path
            .extension()
            .is_some_and(|extension: &OsStr| extension == ProjectReader::SCHEMA_EXTENSION);
        let is_config_file: bool = ProjectConfig::FILE_NAMES
            .iter()
            .any(|name: &&str| path.file_name() == Some(OsStr::new(name)));
        is_schema_file || is_config_file
    }

    /// Moves the `files` folder to the `target` folder.
    ///
    /// # Note
    /// - Another compiler can fetch the same files at the same time, and the first one moves them.
    fn move_files(&self, files: &Path, target: &Path) -> Result<(), String> {
        if let Some(parent) = target.parent() {
            std::fs::create_dir_all(parent)
                .map_err(|error| format!("{}: {error}", parent.display()))?;
        }
        match std::fs::rename(files, target) {
            Err(error) if !target.is_dir() => Err(format!("{}: {error}", target.display())),
            _ => Ok(()),
        }
    }
}

impl GitCache {
    //! Git

    /// Creates a git command in the `repository`.
    fn repository_command(&self, repository: &Path) -> Command {
        let mut command: Command = Command::new("git");
        command.arg(self.option("--git-dir=", repository));
        command
    }

    /// Creates the option with the `name` and the `path`.
    fn option(&self, name: &str, path: &Path) -> OsString {
        let mut option: OsString = OsString::from(name);
        option.push(path);
        option
    }

    /// Runs the git `command`. Returns what it wrote to its output.
    ///
    /// # Errors
    /// Returns what git wrote to its error output.
    fn git(&self, command: &mut Command) -> Result<Vec<u8>, String> {
        for variable in REPOSITORY_VARIABLES {
            command.env_remove(variable);
        }
        if std::env::var_os(PROTOCOLS_VARIABLE).is_none() {
            command.env(PROTOCOLS_VARIABLE, PROTOCOLS);
        }
        let output: Output = command
            .env("GIT_LFS_SKIP_SMUDGE", "1")
            .output()
            .map_err(|error| format!("could not run git: {error}"))?;
        if output.status.success() {
            Ok(output.stdout)
        } else {
            Err(String::from_utf8_lossy(&output.stderr).trim().to_string())
        }
    }
}
