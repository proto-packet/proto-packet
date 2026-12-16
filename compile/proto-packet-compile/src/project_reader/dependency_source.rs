use crate::ProjectSource;
use proto_packet_tree::ModName;

/// A dependency of a project that was read.
#[must_use]
#[derive(Clone, Eq, PartialEq, Debug)]
pub struct DependencySource {
    mount: ModName,
    project: ProjectSource,
}

impl DependencySource {
    //! Construction

    /// Creates a new [DependencySource].
    pub const fn new(mount: ModName, project: ProjectSource) -> Self {
        Self { mount, project }
    }
}

impl DependencySource {
    //! Properties

    /// Gets the mod the dependency is mounted on.
    pub const fn mount(&self) -> &ModName {
        &self.mount
    }

    /// Gets the project of the dependency.
    pub const fn project(&self) -> &ProjectSource {
        &self.project
    }
}

impl DependencySource {
    //! Conversions

    /// Converts the dependency to its mount and its project.
    pub(crate) fn into_parts(self) -> (ModName, ProjectSource) {
        (self.mount, self.project)
    }
}
