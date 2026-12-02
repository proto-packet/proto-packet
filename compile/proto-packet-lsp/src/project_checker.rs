use proto_packet_compile::{CompileError, Compiler, FileWarnings, Linked, SchemaSource};
use proto_packet_gen::rust::RustGenerator;
use proto_packet_tree::LinkedProject;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

/// A checker of projects, which finds the first error across the schema files of a project.
///
/// # Note
/// - An open schema file is checked with its text in the editor, & any other with its file.
#[derive(Clone, Debug)]
pub(crate) struct ProjectChecker<'a> {
    sources: &'a HashMap<PathBuf, &'a str>,
}

impl<'a> ProjectChecker<'a> {
    //! Construction

    /// Creates a new [ProjectChecker] with the `sources` of the open schema files.
    pub(crate) const fn new(sources: &'a HashMap<PathBuf, &'a str>) -> Self {
        Self { sources }
    }
}

impl ProjectChecker<'_> {
    //! Check

    /// Checks the project in the `root` folder. Returns the warnings of each file with warnings.
    pub(crate) fn check_root(&self, root: &Path) -> Result<Vec<FileWarnings>, CompileError> {
        self.compiler().check_sources(self.schema_sources(root)?)
    }

    /// Links the project in the `root` folder.
    pub(crate) fn link_root(&self, root: &Path) -> Result<LinkedProject, CompileError> {
        let (_, project, _): Linked = self.compiler().link_sources(self.schema_sources(root)?)?;
        Ok(project)
    }

    /// Checks the schema file at the `path` alone, as a project of its own.
    ///
    /// # Note
    /// - The folder of the schema file is the root of the project.
    /// - So its mod path is its file name.
    pub(crate) fn check_alone(&self, path: &Path) -> Result<Vec<FileWarnings>, CompileError> {
        let root: &Path = path.parent().unwrap_or(path);
        let schema_source: SchemaSource = self.schema_source(root, path.to_path_buf())?;
        self.compiler().check_sources(vec![schema_source])
    }

    /// Reads the schema files of the project in the `root` folder.
    fn schema_sources(&self, root: &Path) -> Result<Vec<SchemaSource>, CompileError> {
        self.compiler()
            .project_reader()
            .schema_file_paths(root)?
            .into_iter()
            .map(|path: PathBuf| self.schema_source(root, path))
            .collect()
    }

    /// Reads the schema file at the `path` in the `root` folder.
    fn schema_source(&self, root: &Path, path: PathBuf) -> Result<SchemaSource, CompileError> {
        let compiler: Compiler = self.compiler();
        match self.sources.get(&path) {
            Some(source) => {
                compiler
                    .project_reader()
                    .parse_schema_source(root, path, source.to_string())
            }
            None => compiler.project_reader().read_schema_source(root, path),
        }
    }

    /// Creates the compiler of the checks.
    fn compiler(&self) -> Compiler {
        Compiler::new(Box::new(RustGenerator::default()))
    }
}
