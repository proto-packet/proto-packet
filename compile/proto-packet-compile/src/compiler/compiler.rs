use crate::{
    CompileError, DependencySource, FileWarnings, ProjectReader, ProjectSource, SchemaSource,
    TargetWriter,
};
use proto_packet_gen::{GenError, GeneratedFileQueue, Generator, Language};
use proto_packet_link::{LinkError, LinkWarning, ProjectLinker};
use proto_packet_tree::{LinkedProject, ModName, ModPath, Project, TreeError};
use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};

/// The path of the schema file of each mod path, a linked project & its warnings.
///
/// # Note
/// - The mod path a dependency is mounted on has the path of the config file that lists it.
pub type Linked = (BTreeMap<ModPath, PathBuf>, LinkedProject, Vec<LinkWarning>);

/// A compiler of projects.
#[must_use]
pub struct Compiler {
    project_reader: ProjectReader,
    project_linker: ProjectLinker,
    generator: Box<dyn Generator>,
    target_writer: TargetWriter,
    deny_warnings: bool,
}

impl Compiler {
    //! Construction

    /// Creates a new [Compiler] with the `generator`.
    ///
    /// # Note
    /// - A schema file can have the config of every language, & the generator checks its own.
    pub fn new(generator: Box<dyn Generator>) -> Self {
        Self {
            project_reader: ProjectReader::new(Language::config_mods()),
            project_linker: ProjectLinker::default(),
            generator,
            target_writer: TargetWriter,
            deny_warnings: false,
        }
    }

    /// Sets the text of the `open_files`, by their paths. Returns the compiler.
    ///
    /// (see [ProjectReader::with_open_files])
    pub fn with_open_files(mut self, open_files: HashMap<PathBuf, String>) -> Self {
        self.project_reader = self.project_reader.with_open_files(open_files);
        self
    }

    /// Sets that no dependency is fetched. Returns the compiler.
    ///
    /// (see [ProjectReader::without_fetching])
    pub fn without_fetching(mut self) -> Self {
        self.project_reader = self.project_reader.without_fetching();
        self
    }

    /// Sets if the warnings are denied, so a project with warnings fails. Returns the compiler.
    ///
    /// # Note
    /// - An error of the project comes before its denied warnings.
    /// - A compile with denied warnings writes nothing.
    pub const fn with_deny_warnings(mut self, deny_warnings: bool) -> Self {
        self.deny_warnings = deny_warnings;
        self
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
    /// Returns the warnings of each schema file with warnings.
    ///
    /// # Note
    /// - All code is generated before the `target` folder is written.
    /// - The files of the `target` folder are replaced. (see [TargetWriter::write])
    pub fn compile(&self, source: &Path, target: &Path) -> Result<Vec<FileWarnings>, CompileError> {
        self.check_source_outside_target(source, target)?;
        let (queue, warnings): (GeneratedFileQueue, Vec<FileWarnings>) = self.generate(source)?;
        self.target_writer.write(target, &queue)?;
        Ok(warnings)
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
    ///
    /// Returns the code, & the warnings of each schema file with warnings.
    pub fn generate(
        &self,
        source: &Path,
    ) -> Result<(GeneratedFileQueue, Vec<FileWarnings>), CompileError> {
        self.generate_project(self.project_reader.read_project(source)?)
    }

    /// Generates the code of the project that was read as the `source`.
    ///
    /// Returns the code, & the warnings of each schema file with warnings.
    ///
    /// # Note
    /// - The code of the dependencies isn't generated, since each is compiled on its own.
    pub fn generate_project(
        &self,
        source: ProjectSource,
    ) -> Result<(GeneratedFileQueue, Vec<FileWarnings>), CompileError> {
        let ((file_paths, project, warnings), sources): (Linked, BTreeMap<PathBuf, String>) =
            self.link_with_text(source)?;
        self.check_language(&file_paths, &sources, &project)?;
        let queue: GeneratedFileQueue = GeneratedFileQueue::default();
        self.generator
            .generate(&project, &queue)
            .map_err(|error: GenError| self.gen_error(&file_paths, &sources, error))?;
        Ok((queue, self.file_warnings(&file_paths, &sources, warnings)?))
    }
}

impl Compiler {
    //! Check

    /// Checks that the code of the project in the `source` folder can be generated.
    ///
    /// Returns the warnings of each schema file with warnings.
    pub fn check(&self, source: &Path) -> Result<Vec<FileWarnings>, CompileError> {
        self.check_project(self.project_reader.read_project(source)?)
    }

    /// Checks that the code of the project that was read as the `source` can be generated.
    ///
    /// Returns the warnings of each schema file with warnings.
    pub fn check_project(&self, source: ProjectSource) -> Result<Vec<FileWarnings>, CompileError> {
        let ((file_paths, project, warnings), sources): (Linked, BTreeMap<PathBuf, String>) =
            self.link_with_text(source)?;
        self.check_language(&file_paths, &sources, &project)?;
        self.generator
            .check(&project)
            .map_err(|error: GenError| self.gen_error(&file_paths, &sources, error))?;
        self.file_warnings(&file_paths, &sources, warnings)
    }

    /// Checks that the generator can use the code of the dependencies of the `project`.
    fn check_language(
        &self,
        file_paths: &BTreeMap<ModPath, PathBuf>,
        sources: &BTreeMap<PathBuf, String>,
        project: &LinkedProject,
    ) -> Result<(), CompileError> {
        let language: Language = self.generator.language();
        match project.mounts().next() {
            Some(mount) if !language.has_dependencies() => {
                let mount: ModPath = ModPath::from(mount.to_ref());
                let error: GenError = GenError::UnsupportedDependency { language, mount };
                Err(self.gen_error(file_paths, sources, error))
            }
            _ => Ok(()),
        }
    }
}

impl Compiler {
    //! Link

    /// Creates & links the project that was read as the `source`, & checks its structs.
    ///
    /// Returns the path of the schema file of each mod path, the linked project & its warnings.
    pub fn link_project(&self, source: ProjectSource) -> Result<Linked, CompileError> {
        let (linked, _): (Linked, BTreeMap<PathBuf, String>) = self.link_with_text(source)?;
        Ok(linked)
    }

    /// Creates and links the project while retaining the schema source text for spans.
    pub(crate) fn link_with_text(
        &self,
        mut source: ProjectSource,
    ) -> Result<(Linked, BTreeMap<PathBuf, String>), CompileError> {
        let file_paths: BTreeMap<ModPath, PathBuf> = self.file_paths(&source);
        let sources: BTreeMap<PathBuf, String> = self.file_sources(source.schema_sources());
        let mut project: Project = self
            .project_reader
            .create_project(source.take_schema_sources())?;
        project.set_packages(source.take_packages().into());
        self.add_dependencies(&mut project, source)?;
        let (project, warnings): (LinkedProject, Vec<LinkWarning>) = self
            .project_linker
            .link(project)
            .map_err(|error: LinkError| self.link_error(&file_paths, &sources, error))?;
        self.check_structs(&file_paths, &sources, &project)?;
        Ok(((file_paths, project, warnings), sources))
    }

    /// Links each dependency of the `source`, and adds it to the `project`.
    ///
    /// # Note
    /// - An error of a dependency is in its own schema files.
    /// - The warnings of a dependency are left to its own compile.
    fn add_dependencies(
        &self,
        project: &mut Project,
        mut source: ProjectSource,
    ) -> Result<(), CompileError> {
        for dependency in source.take_dependencies() {
            let (mount, dependency): (ModName, ProjectSource) = dependency.into_parts();
            let (_, dependency, _): Linked = self.link_project(dependency)?;
            project
                .add_dependency(mount, dependency)
                .map_err(|error: TreeError| CompileError::Tree {
                    path: source
                        .config_path()
                        .map(Path::to_path_buf)
                        .unwrap_or_default(),
                    error,
                })?;
        }
        Ok(())
    }

    /// Gets the link `warnings` of each schema file with warnings, with its path and its source.
    ///
    /// # Errors
    /// Returns an error if the warnings are denied and there are any.
    fn file_warnings(
        &self,
        file_paths: &BTreeMap<ModPath, PathBuf>,
        sources: &BTreeMap<PathBuf, String>,
        warnings: Vec<LinkWarning>,
    ) -> Result<Vec<FileWarnings>, CompileError> {
        let mut by_file: BTreeMap<ModPath, Vec<LinkWarning>> = BTreeMap::default();
        for warning in warnings {
            by_file
                .entry(warning.mod_path().clone())
                .or_default()
                .push(warning);
        }
        let warnings: Vec<FileWarnings> = by_file
            .into_iter()
            .map(|(mod_path, warnings): (ModPath, Vec<LinkWarning>)| {
                let path: PathBuf = self.file_path(file_paths, &mod_path);
                FileWarnings::new(path.clone(), self.source_text(sources, &path), warnings)
            })
            .collect();
        if self.deny_warnings && !warnings.is_empty() {
            Err(CompileError::Warnings { warnings })
        } else {
            Ok(warnings)
        }
    }

    /// Collects the retained source text of each schema file by its path.
    fn file_sources(&self, schema_sources: &[SchemaSource]) -> BTreeMap<PathBuf, String> {
        schema_sources
            .iter()
            .filter(|schema_source: &&SchemaSource| !schema_source.source().is_empty())
            .map(|schema_source: &SchemaSource| {
                (
                    schema_source.file_path().to_path_buf(),
                    schema_source.source().to_string(),
                )
            })
            .collect()
    }

    /// Gets the path of the schema file of each mod path of the `source`.
    ///
    /// # Note
    /// - The mod path a dependency is mounted on has the path of the config file.
    fn file_paths(&self, source: &ProjectSource) -> BTreeMap<ModPath, PathBuf> {
        let config_path: &Path = source.config_path().unwrap_or(Path::new(""));
        let mounts = source
            .dependencies()
            .iter()
            .map(|dependency: &DependencySource| {
                (
                    ModPath::from(dependency.mount().to_ref()),
                    config_path.to_path_buf(),
                )
            });
        let schema_files = source
            .schema_sources()
            .iter()
            .map(|schema_source: &SchemaSource| {
                (
                    schema_source.mod_path().clone(),
                    schema_source.file_path().to_path_buf(),
                )
            });
        mounts.chain(schema_files).collect()
    }

    /// Gets the path of the schema file with the `mod_path`, from the `file_paths`.
    ///
    /// # Note
    /// - It is the path of the config file for the mod path a dependency is mounted on.
    pub(crate) fn file_path(
        &self,
        file_paths: &BTreeMap<ModPath, PathBuf>,
        mod_path: &ModPath,
    ) -> PathBuf {
        let path: Option<&PathBuf> = file_paths.get(mod_path);
        debug_assert!(path.is_some(), "the mod path must be of a schema file");

        path.cloned().unwrap_or_default()
    }

    /// Gets the source text of the schema file at the `path` from retained `sources` or disk.
    pub(crate) fn source_text(&self, sources: &BTreeMap<PathBuf, String>, path: &Path) -> String {
        sources
            .get(path)
            .cloned()
            .unwrap_or_else(|| std::fs::read_to_string(path).unwrap_or_default())
    }

    /// Creates the compile error of the link `error`, with the path and the source of its schema file.
    fn link_error(
        &self,
        file_paths: &BTreeMap<ModPath, PathBuf>,
        sources: &BTreeMap<PathBuf, String>,
        error: LinkError,
    ) -> CompileError {
        let path: PathBuf = self.file_path(file_paths, error.mod_path());
        CompileError::Link {
            source: self.source_text(sources, &path),
            path,
            error: Box::new(error),
        }
    }

    /// Creates the compile error of the gen `error`, with the path and the source of its schema file.
    fn gen_error(
        &self,
        file_paths: &BTreeMap<ModPath, PathBuf>,
        sources: &BTreeMap<PathBuf, String>,
        error: GenError,
    ) -> CompileError {
        let path: PathBuf = self.file_path(file_paths, error.mod_path());
        CompileError::Gen {
            source: self.source_text(sources, &path),
            path,
            error: Box::new(error),
        }
    }
}
