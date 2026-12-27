use clerr::{Report, Severity};
use proto_packet_compile::{
    CompileError, Compiler, DependencyFrom, FileWarnings, ProjectConfig, ProjectReader,
};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

/// The compile of a project in a build script.
#[must_use]
#[derive(Clone, Debug)]
pub(crate) struct SchemaBuild {
    source: PathBuf,
    target: PathBuf,
}

impl SchemaBuild {
    //! Constants

    /// The folder of the generated code in the output folder of the build script.
    ///
    /// # Note
    /// - The `include_schema!` macro of the runtime includes the code from it.
    const TARGET_FOLDER: &'static str = "proto-packet";
}

impl SchemaBuild {
    //! Construction

    /// Creates the [SchemaBuild].
    pub(crate) fn new(source: &Path, out_dir: &Path) -> Self {
        Self {
            source: source.to_path_buf(),
            target: out_dir.join(Self::TARGET_FOLDER),
        }
    }
}

impl SchemaBuild {
    //! Run

    /// Compiles the project, and tells Cargo its warnings and the folders it was read from.
    pub(crate) fn run(&self) -> Result<(), Vec<Report>> {
        let config: ProjectConfig = self.config(self.source.as_path())?;
        let warnings: Vec<FileWarnings> = Compiler::new(Box::new(config.rust().generator()))
            .compile(self.source.as_path(), self.target.as_path())
            .map_err(|error: CompileError| error.reports())?;
        self.print_warnings(warnings.as_slice());
        self.print_folders()
    }

    /// Reads the config of the project in the `folder`, which is the default without one.
    fn config(&self, folder: &Path) -> Result<ProjectConfig, Vec<Report>> {
        let config: Option<(PathBuf, ProjectConfig)> = ProjectReader::new(Vec::default())
            .read_config(folder)
            .map_err(|error: CompileError| error.reports())?;
        Ok(config
            .map(|(_, config): (PathBuf, ProjectConfig)| config)
            .unwrap_or_default())
    }

    /// Prints the `warnings` as warnings of the build.
    ///
    /// # Note
    /// - A warning of a build is one line, so each line of a report is a warning.
    fn print_warnings(&self, warnings: &[FileWarnings]) {
        for report in warnings
            .iter()
            .flat_map(|file: &FileWarnings| file.reports(Severity::Warning))
        {
            for line in report.to_string().lines() {
                println!("cargo::warning={line}");
            }
        }
    }
}

impl SchemaBuild {
    //! Folders

    /// Prints the folders of the project and its dependencies, whose changes run the build script.
    fn print_folders(&self) -> Result<(), Vec<Report>> {
        let mut folders: BTreeSet<PathBuf> = BTreeSet::default();
        self.add_folders(self.source.clone(), &mut folders)?;
        for folder in folders {
            println!("cargo::rerun-if-changed={}", folder.display());
        }
        Ok(())
    }

    /// Adds the `folder` of a project and the folders of its dependencies to the `folders`.
    ///
    /// # Note
    /// - The files of a dependency from git never change, since it is from a tag or a commit.
    fn add_folders(
        &self,
        folder: PathBuf,
        folders: &mut BTreeSet<PathBuf>,
    ) -> Result<(), Vec<Report>> {
        if !folders.insert(folder.clone()) {
            return Ok(());
        }
        let config: ProjectConfig = self.config(folder.as_path())?;
        for dependency in config.dependencies() {
            if let DependencyFrom::Path(path) = dependency.from() {
                self.add_folders(folder.join(path), folders)?;
            }
        }
        Ok(())
    }
}
