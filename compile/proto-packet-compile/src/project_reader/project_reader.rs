/// A reader of projects.
#[must_use]
#[non_exhaustive]
#[derive(Debug, Default)]
pub struct ProjectReader;

impl ProjectReader {
    //! Constants

    /// The extension of a schema file.
    pub const SCHEMA_EXTENSION: &'static str = "pps";
}
