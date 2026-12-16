use std::collections::HashMap;
use std::io::Error;
use std::path::{Path, PathBuf};

/// A reader of projects.
#[must_use]
#[derive(Clone, Debug)]
pub struct ProjectReader {
    config_mods: Vec<&'static str>,
    open_files: HashMap<PathBuf, String>,
}

impl ProjectReader {
    //! Constants

    /// The extension of a schema file.
    pub const SCHEMA_EXTENSION: &'static str = "pps";
}

impl ProjectReader {
    //! Construction

    /// Creates a new [ProjectReader].
    ///
    /// # Note
    /// - The `config_mods` are the mods of the config names that the generators read.
    pub fn new(config_mods: Vec<&'static str>) -> Self {
        Self {
            config_mods,
            open_files: HashMap::default(),
        }
    }

    /// Sets the text of the `open_files`, by their paths. Returns the reader itself.
    ///
    /// # Note
    /// - The text of an open file is used in place of its file. (ex: a file an editor has open)
    pub fn with_open_files(mut self, open_files: HashMap<PathBuf, String>) -> Self {
        self.open_files = open_files;
        self
    }
}

impl ProjectReader {
    //! Properties

    /// Gets the mods of the config names that the generators read.
    pub fn config_mods(&self) -> &[&'static str] {
        self.config_mods.as_slice()
    }
}

impl ProjectReader {
    //! Read Text

    /// Reads the text of the file at the `path`, which is its open text if it is open.
    pub(crate) fn read_text(&self, path: &Path) -> Result<String, Error> {
        match self.open_files.get(path) {
            Some(text) => Ok(text.clone()),
            None => std::fs::read_to_string(path),
        }
    }
}
