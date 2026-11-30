/// A reader of projects.
#[must_use]
#[derive(Clone, Debug)]
pub struct ProjectReader {
    config_mods: Vec<&'static str>,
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
    pub const fn new(config_mods: Vec<&'static str>) -> Self {
        Self { config_mods }
    }
}

impl ProjectReader {
    //! Properties

    /// Gets the mods of the config names that the generators read.
    pub fn config_mods(&self) -> &[&'static str] {
        self.config_mods.as_slice()
    }
}
