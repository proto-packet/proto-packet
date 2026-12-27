use proto_packet_compile::{
    CompileError, Compiler, FileWarnings, Linked, ProjectConfig, ProjectReader, ProjectSource,
    SchemaSource,
};
use proto_packet_gen::rust::RustGenerator;
use proto_packet_tree::LinkedProject;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

/// A checker of projects, which finds the first error across the schema files of a project.
///
/// # Note
/// - An open schema file is checked with its text in the editor, and any other with its file.
/// - No dependency is fetched, so an editor never waits for a network.
#[must_use]
pub(crate) struct ProjectChecker {
    compiler: Compiler,
}

impl ProjectChecker {
    //! Construction

    /// Creates a new [ProjectChecker] with the `sources` of the open schema files.
    pub(crate) fn new(sources: &HashMap<PathBuf, &str>) -> Self {
        let open_files: HashMap<PathBuf, String> = sources
            .iter()
            .map(|(path, source): (&PathBuf, &&str)| (path.clone(), source.to_string()))
            .collect();
        Self {
            compiler: Compiler::new(Box::new(RustGenerator::default()))
                .with_open_files(open_files)
                .without_fetching(),
        }
    }
}

impl ProjectChecker {
    //! Check

    /// Checks the project in the `root` folder. Returns the warnings of each file with warnings.
    pub(crate) fn check_root(&self, root: &Path) -> Result<Vec<FileWarnings>, CompileError> {
        let project: ProjectSource = self.reader().read_project(root)?;
        let generator: RustGenerator = self
            .reader()
            .read_config(root)?
            .map(|(_, config): (PathBuf, ProjectConfig)| config.rust().generator())
            .unwrap_or_default();
        Compiler::new(Box::new(generator)).check_project(project)
    }

    /// Links the project in the `root` folder.
    pub(crate) fn link_root(&self, root: &Path) -> Result<LinkedProject, CompileError> {
        let project: ProjectSource = self.reader().read_project(root)?;
        let (_, project, _): Linked = self.compiler.link_project(project)?;
        Ok(project)
    }

    /// Checks the schema file at the `path` alone, as a project of its own.
    ///
    /// # Note
    /// - The folder of the schema file is the root of the project.
    /// - So its mod path is its file name.
    pub(crate) fn check_alone(&self, path: &Path) -> Result<Vec<FileWarnings>, CompileError> {
        let root: &Path = path.parent().unwrap_or(path);
        let schema_source: SchemaSource =
            self.reader().read_schema_source(root, path.to_path_buf())?;
        self.compiler
            .check_project(ProjectSource::from(vec![schema_source]))
    }

    /// Gets the reader of projects, which has the open schema files.
    fn reader(&self) -> &ProjectReader {
        self.compiler.project_reader()
    }
}
