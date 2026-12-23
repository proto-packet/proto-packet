use proto_packet_tree::{ModPath, SchemaFile};
use std::path::{Path, PathBuf};

/// A schema file that was read from a file, with its file path and its mod path.
#[must_use]
#[derive(Clone, Eq, PartialEq, Debug)]
pub struct SchemaSource {
    file_path: PathBuf,
    mod_path: ModPath,
    schema_file: SchemaFile,
    source: String,
}

impl SchemaSource {
    //! Construction

    /// Creates a new [SchemaSource].
    pub const fn new(file_path: PathBuf, mod_path: ModPath, schema_file: SchemaFile) -> Self {
        Self {
            file_path,
            mod_path,
            schema_file,
            source: String::new(),
        }
    }

    /// Attaches the original schema `source` text.
    pub fn with_source(mut self, source: String) -> Self {
        self.source = source;
        self
    }
}

impl SchemaSource {
    //! Properties

    /// Gets the file path.
    pub fn file_path(&self) -> &Path {
        self.file_path.as_path()
    }

    /// Gets the mod path.
    pub const fn mod_path(&self) -> &ModPath {
        &self.mod_path
    }

    /// Gets the validated schema file.
    pub const fn schema_file(&self) -> &SchemaFile {
        &self.schema_file
    }

    /// Gets the original schema source text, if retained.
    pub fn source(&self) -> &str {
        self.source.as_str()
    }
}

impl SchemaSource {
    //! Conversions

    /// Converts the schema source to its mod path and its schema file.
    pub fn into_schema(self) -> (ModPath, SchemaFile) {
        (self.mod_path, self.schema_file)
    }
}
