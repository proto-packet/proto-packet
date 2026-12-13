use crate::{CompileError, ProjectReader, SchemaSource};
use custom_string::ValidationError;
use proto_packet_parse::SchemaFileTree;
use proto_packet_tree::{ModName, ModPath, SchemaFile};
use proto_packet_validate::{SchemaFileValidator, ValidateError};
use std::io::Error;
use std::path::{Path, PathBuf};

impl ProjectReader {
    //! Read Schema Source

    /// Reads, parses & validates the schema file at the `path` in the `source` folder.
    ///
    /// # Note
    /// - The `source` folder is the root of the project.
    /// - The mod path is the path from the root, without the extension. (ex: `a/b.pps` is `a.b`)
    pub fn read_schema_source(
        &self,
        source: &Path,
        path: PathBuf,
    ) -> Result<SchemaSource, CompileError> {
        let text: String = std::fs::read_to_string(path.as_path()).map_err(|error: Error| {
            CompileError::ReadSchemaFile {
                path: path.clone(),
                error,
            }
        })?;
        self.parse_schema_source(source, path, text)
    }

    /// Parses & validates the `text` of the schema file at the `path` in the `source` folder.
    ///
    /// # Note
    /// - The `text` isn't read from the file. (ex: the text of a file an editor has open)
    pub fn parse_schema_source(
        &self,
        source: &Path,
        path: PathBuf,
        text: String,
    ) -> Result<SchemaSource, CompileError> {
        let mod_path: ModPath = self.mod_path(source, path.as_path())?;
        let schema_file: SchemaFile = self.parse_and_validate(path.as_path(), text.as_str())?;
        Ok(SchemaSource::new(path, mod_path, schema_file).with_source(text))
    }

    /// Parses & validates the `source` of the schema file at the `path`.
    pub fn schema_file(&self, path: &Path, source: String) -> Result<SchemaFile, CompileError> {
        self.parse_and_validate(path, source.as_str())
    }

    /// Parses and validates the borrowed `source` text of the schema file at the `path`.
    fn parse_and_validate(&self, path: &Path, source: &str) -> Result<SchemaFile, CompileError> {
        let tree: SchemaFileTree = match SchemaFileTree::parse_source(source) {
            Ok(tree) => tree,
            Err(errors) => {
                return Err(CompileError::Parse {
                    path: path.to_path_buf(),
                    source: source.to_string(),
                    errors,
                });
            }
        };
        SchemaFileValidator::new(source, self.config_mods())
            .validate(&tree)
            .map_err(|errors: Vec<ValidateError>| CompileError::Validate {
                path: path.to_path_buf(),
                source: source.to_string(),
                errors,
            })
    }

    /// Gets the mod path of the schema file at the `path` in the `source` folder.
    ///
    /// # Note
    /// - The `path` must be in the `source` folder.
    /// - Each folder & the file name without the extension must be a mod name.
    fn mod_path(&self, source: &Path, path: &Path) -> Result<ModPath, CompileError> {
        let invalid = |message: &'static str| CompileError::InvalidModPath {
            path: path.to_path_buf(),
            message,
        };
        let relative: PathBuf = match path.strip_prefix(source) {
            Ok(relative) => relative.with_extension(""),
            Err(_) => return Err(invalid("the schema file must be in the source folder")),
        };
        let mut mod_names: Vec<&str> = Vec::default();
        for name in relative.iter() {
            let name: &str = name
                .to_str()
                .ok_or_else(|| invalid("paths must be UTF-8"))?;
            let name: &str = ModName::validate(name)
                .map_err(|error: ValidationError| invalid(error.message()))?;
            mod_names.push(name);
        }
        ModPath::new(mod_names.join(".")).map_err(|error: ValidationError| invalid(error.message()))
    }
}
