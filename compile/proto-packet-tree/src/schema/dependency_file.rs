use crate::{ModPath, SchemaFile};

/// A schema file of a dependency of a project.
///
/// # Contract
/// - The mount is a prefix of the mod path of the schema file.
/// - Every named type and sub-service has its mod path from the root of the project with the
///   dependency.
#[must_use]
#[derive(Clone, Eq, PartialEq, Hash, Debug)]
pub struct DependencyFile {
    mount: ModPath,
    schema_file: SchemaFile,
}

impl DependencyFile {
    //! Construction

    /// Creates a new [DependencyFile].
    pub(crate) const fn new(mount: ModPath, schema_file: SchemaFile) -> Self {
        Self { mount, schema_file }
    }
}

impl DependencyFile {
    //! Properties

    /// Gets the mod path the dependency is mounted on.
    ///
    /// # Note
    /// - A dependency of a dependency is mounted in it. (ex: `cards.core`)
    #[must_use]
    pub const fn mount(&self) -> &ModPath {
        &self.mount
    }

    /// Checks if the project lists the dependency, so it can name its types.
    #[must_use]
    pub fn is_direct(&self) -> bool {
        self.mount.split_first().1.is_none()
    }

    /// Gets the schema file.
    pub const fn schema_file(&self) -> &SchemaFile {
        &self.schema_file
    }
}

impl DependencyFile {
    //! Conversions

    /// Converts the dependency file to its mount and its schema file.
    pub(crate) fn into_parts(self) -> (ModPath, SchemaFile) {
        (self.mount, self.schema_file)
    }
}
