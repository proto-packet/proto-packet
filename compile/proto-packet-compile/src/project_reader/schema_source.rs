use proto_packet_tree::{ModPath, SchemaFile};
use std::path::{Path, PathBuf};

/// A schema file that was read from a file, with its file path & its mod path.
#[must_use]
#[derive(Clone, Eq, PartialEq, Debug)]
pub struct SchemaSource {
    file_path: PathBuf,
    mod_path: ModPath,
    schema_file: SchemaFile,
}

impl SchemaSource {
    //! Construction

    /// Creates a new [SchemaSource].
    pub const fn new(file_path: PathBuf, mod_path: ModPath, schema_file: SchemaFile) -> Self {
        Self {
            file_path,
            mod_path,
            schema_file,
        }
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
}

impl SchemaSource {
    //! Conversions

    /// Converts the schema source to its mod path & its schema file.
    pub fn into_schema(self) -> (ModPath, SchemaFile) {
        (self.mod_path, self.schema_file)
    }
}
