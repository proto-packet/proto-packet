use crate::{CompileError, ProjectReader, SchemaSource, TargetWriter};
use proto_packet_gen::{GenError, GeneratedFileQueue, Generator};
use proto_packet_link::{LinkError, ProjectLinker};
use proto_packet_tree::{LinkedProject, ModPath, Project};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// A compiler of projects.
#[must_use]
pub struct Compiler {
    project_reader: ProjectReader,
    project_linker: ProjectLinker,
    generator: Box<dyn Generator>,
    target_writer: TargetWriter,
}

impl Compiler {
    //! Construction

    /// Creates a new [Compiler] with the `generator`.
    pub fn new(generator: Box<dyn Generator>) -> Self {
        Self {
            project_reader: ProjectReader::new(vec![generator.config_mod()]),
            project_linker: ProjectLinker::default(),
            generator,
            target_writer: TargetWriter,
        }
    }
}

impl Compiler {
    //! Properties

    /// Gets the reader of projects, which accepts the config of the generator.
    pub fn project_reader(&self) -> &ProjectReader {
        &self.project_reader
    }
}

impl Compiler {
    //! Compile

    /// Compiles the project in the `source` folder to code in the `target` folder.
    ///
    /// # Note
    /// - All code is generated before the `target` folder is written.
    /// - The files of the `target` folder are replaced. (see [TargetWriter::write])
    pub fn compile(&self, source: &Path, target: &Path) -> Result<(), CompileError> {
        self.check_source_outside_target(source, target)?;
        let queue: GeneratedFileQueue = self.generate(source)?;
        self.target_writer.write(target, &queue)
    }

    /// Checks that the `target` folder doesn't hold the `source` folder.
    ///
    /// # Note
    /// - A `target` folder that doesn't exist yet holds nothing.
    fn check_source_outside_target(
        &self,
        source: &Path,
        target: &Path,
    ) -> Result<(), CompileError> {
        let (Ok(source_path), Ok(target_path)) =
            (std::fs::canonicalize(source), std::fs::canonicalize(target))
        else {
            return Ok(());
        };
        if source_path.starts_with(target_path.as_path()) {
            Err(CompileError::SourceInTarget {
                path: target.to_path_buf(),
            })
        } else {
            Ok(())
        }
    }

    /// Generates the code of the project in the `source` folder.
    pub fn generate(&self, source: &Path) -> Result<GeneratedFileQueue, CompileError> {
        let schema_sources: Vec<SchemaSource> = self.project_reader.read_schema_sources(source)?;
        self.generate_sources(schema_sources)
    }

    /// Generates the code of the project of the `schema_sources`.
    pub fn generate_sources(
        &self,
        schema_sources: Vec<SchemaSource>,
    ) -> Result<GeneratedFileQueue, CompileError> {
        let (file_paths, project): (BTreeMap<ModPath, PathBuf>, LinkedProject) =
            self.linked_project(schema_sources)?;
        let queue: GeneratedFileQueue = GeneratedFileQueue::default();
        self.generator
            .generate(&project, &queue)
            .map_err(|error: GenError| self.gen_error(&file_paths, error))?;
        Ok(queue)
    }
}

impl Compiler {
    //! Check

    /// Checks that the code of the project in the `source` folder can be generated.
    pub fn check(&self, source: &Path) -> Result<(), CompileError> {
        let schema_sources: Vec<SchemaSource> = self.project_reader.read_schema_sources(source)?;
        self.check_sources(schema_sources)
    }

    /// Checks that the code of the project of the `schema_sources` can be generated.
    pub fn check_sources(&self, schema_sources: Vec<SchemaSource>) -> Result<(), CompileError> {
        let (file_paths, project): (BTreeMap<ModPath, PathBuf>, LinkedProject) =
            self.linked_project(schema_sources)?;
        self.generator
            .check(&project)
            .map_err(|error: GenError| self.gen_error(&file_paths, error))
    }
}

impl Compiler {
    //! Link

    /// Creates & links the project of the `schema_sources`, & checks its structs.
    ///
    /// # Note
    /// - Returns the path of the schema file of each mod path, & the linked project.
    fn linked_project(
        &self,
        schema_sources: Vec<SchemaSource>,
    ) -> Result<(BTreeMap<ModPath, PathBuf>, LinkedProject), CompileError> {
        let file_paths: BTreeMap<ModPath, PathBuf> = self.file_paths(&schema_sources);
        let project: Project = self.project_reader.create_project(schema_sources)?;
        let project: LinkedProject = self
            .project_linker
            .link(project)
            .map_err(|error: LinkError| self.link_error(&file_paths, error))?;
        self.check_structs(&file_paths, &project)?;
        Ok((file_paths, project))
    }

    /// Gets the path of the schema file of each mod path of the `schema_sources`.
    fn file_paths(&self, schema_sources: &[SchemaSource]) -> BTreeMap<ModPath, PathBuf> {
        schema_sources
            .iter()
            .map(|schema_source: &SchemaSource| {
                (
                    schema_source.mod_path().clone(),
                    schema_source.file_path().to_path_buf(),
                )
            })
            .collect()
    }

    /// Gets the path of the schema file with the `mod_path`, from the `file_paths`.
    pub(crate) fn file_path(
        &self,
        file_paths: &BTreeMap<ModPath, PathBuf>,
        mod_path: &ModPath,
    ) -> PathBuf {
        let path: Option<&PathBuf> = file_paths.get(mod_path);
        debug_assert!(path.is_some(), "the mod path must be of a schema file");

        path.cloned().unwrap_or_default()
    }

    /// Reads the source of the schema file at the `path` again, to find the span of an error.
    ///
    /// # Note
    /// - A file that can't be read again has an empty source, & its error has no span.
    pub(crate) fn read_source(&self, path: &Path) -> String {
        std::fs::read_to_string(path).unwrap_or_default()
    }

    /// Creates the compile error of the link `error`, with the path & the source of its schema file.
    fn link_error(
        &self,
        file_paths: &BTreeMap<ModPath, PathBuf>,
        error: LinkError,
    ) -> CompileError {
        let path: PathBuf = self.file_path(file_paths, error.mod_path());
        CompileError::Link {
            source: self.read_source(&path),
            path,
            error: Box::new(error),
        }
    }

    /// Creates the compile error of the gen `error`, with the path & the source of its schema file.
    fn gen_error(&self, file_paths: &BTreeMap<ModPath, PathBuf>, error: GenError) -> CompileError {
        let path: PathBuf = self.file_path(file_paths, error.mod_path());
        CompileError::Gen {
            source: self.read_source(&path),
            path,
            error: Box::new(error),
        }
    }
}
