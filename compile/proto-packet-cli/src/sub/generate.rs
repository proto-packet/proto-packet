use crate::{CliError, Command};
use clerr::Report;
use clerr::colored;
use clerr::colored::Colorize;
use proto_packet_compile::{CompileError, ProjectReader, SchemaSource};
use proto_packet_gen::rust::RustGenerator;
use proto_packet_gen::{GeneratedFile, GeneratedFileQueue};
use proto_packet_tree::TypeDec;
use std::io::{Error, IsTerminal};
use std::path::{Path, PathBuf};

impl Command {
    //! Generate

    /// Generates the Rust code of the schema `file` & prints its files.
    ///
    /// # Note
    /// - With a `root` folder, the schema file is a part of the project in it.
    /// - Without one, the schema file is a project of its own.
    /// - The separators have colors only when the standard output is a terminal.
    pub(crate) fn generate(&self, file: &Path, root: Option<&Path>) -> Result<(), Vec<Report>> {
        let files: Vec<GeneratedFile> = match root {
            Some(root) => self.generate_in_root(root, file)?,
            None => self.generate_alone(file)?,
        };
        colored::control::set_override(std::io::stdout().is_terminal());
        let mut output: String = String::default();
        for generated in files {
            self.add_generated_file(&mut output, &generated);
        }
        self.print(output.as_str())
    }

    /// Adds the `generated` file to the `output`, under a separator with its path.
    fn add_generated_file(&self, output: &mut String, generated: &GeneratedFile) {
        let separator: String = format!("--- {}", generated.path().display());
        output.push_str(separator.bright_blue().bold().to_string().as_str());
        output.push('\n');
        output.push_str(generated.content());
        output.push('\n');
    }

    /// Takes the files of the `queue`, sorted by path.
    fn sorted_files(&self, queue: &GeneratedFileQueue) -> Vec<GeneratedFile> {
        let mut files: Vec<GeneratedFile> = std::iter::from_fn(|| queue.pop()).collect();
        files.sort_by(|a: &GeneratedFile, b: &GeneratedFile| a.path().cmp(b.path()));
        files
    }
}

impl Command {
    //! Generate in a Root Folder

    /// Generates the files of the types of the schema `file`, in the project of the `root` folder.
    ///
    /// # Note
    /// - The schema file can use the types of the other schema files of the project.
    /// - The whole project is generated, so the errors of every schema file are found.
    /// - Only the files of the types of the schema file are kept.
    fn generate_in_root(
        &self,
        root: &Path,
        file: &Path,
    ) -> Result<Vec<GeneratedFile>, Vec<Report>> {
        let path: PathBuf = self.path_in_root(root, file)?;
        let schema_source: SchemaSource = ProjectReader::default()
            .read_schema_source(root, path)
            .map_err(|error: CompileError| error.reports())?;
        let type_paths: Vec<PathBuf> = self.type_paths(&RustGenerator::default(), &schema_source);
        let queue: GeneratedFileQueue = self
            .compiler()
            .generate(root)
            .map_err(|error: CompileError| error.reports())?;
        let mut files: Vec<GeneratedFile> = self.sorted_files(&queue);
        files.retain(|generated: &GeneratedFile| {
            type_paths
                .iter()
                .any(|path: &PathBuf| generated.path().starts_with(path))
        });
        Ok(files)
    }

    /// Gets the path of the files of each type of the `schema_source`, made by the `generator`.
    fn type_paths(&self, generator: &RustGenerator, schema_source: &SchemaSource) -> Vec<PathBuf> {
        let mod_folder: PathBuf = generator.mod_folder(schema_source.mod_path().to_ref());
        schema_source
            .schema_file()
            .type_decs()
            .iter()
            .map(|type_dec: &TypeDec| generator.type_dec_path(mod_folder.as_path(), type_dec))
            .collect()
    }

    /// Gets the path of the schema `file` as a path in the `root` folder.
    ///
    /// # Note
    /// - A schema file that is a symbolic link is in the folder of the link.
    fn path_in_root(&self, root: &Path, file: &Path) -> Result<PathBuf, Vec<Report>> {
        let root_path: PathBuf = self.canonical(root)?;
        let file_path: PathBuf = match (file.parent(), file.file_name()) {
            (Some(folder), Some(name)) if !folder.as_os_str().is_empty() => {
                self.canonical(folder)?.join(name)
            }
            (Some(_), Some(name)) => self.canonical(Path::new("."))?.join(name),
            _ => self.canonical(file)?,
        };
        match file_path.strip_prefix(root_path.as_path()) {
            Ok(relative) => Ok(root.join(relative)),
            Err(_) => Err(vec![
                CliError::FileNotInRoot {
                    path: file.to_path_buf(),
                    root: root.to_path_buf(),
                }
                .report(),
            ]),
        }
    }

    /// Gets the canonical form of the `path`.
    fn canonical(&self, path: &Path) -> Result<PathBuf, Vec<Report>> {
        std::fs::canonicalize(path).map_err(|error: Error| {
            vec![
                CliError::FindPath {
                    path: path.to_path_buf(),
                    error,
                }
                .report(),
            ]
        })
    }
}

impl Command {
    //! Generate Alone

    /// Generates the files of the schema `file`, as a project of its own.
    ///
    /// # Note
    /// - The folder of the schema file is the root, so its mod path is its file name.
    /// - An import of another schema file doesn't link.
    fn generate_alone(&self, file: &Path) -> Result<Vec<GeneratedFile>, Vec<Report>> {
        let root: &Path = file.parent().unwrap_or(file);
        let schema_source: SchemaSource = ProjectReader::default()
            .read_schema_source(root, file.to_path_buf())
            .map_err(|error: CompileError| error.reports())?;
        let queue: GeneratedFileQueue = self
            .compiler()
            .generate_sources(vec![schema_source])
            .map_err(|error: CompileError| error.reports())?;
        Ok(self.sorted_files(&queue))
    }
}
