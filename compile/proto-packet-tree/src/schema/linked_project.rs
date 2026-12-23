use crate::Project;
use std::ops::Deref;

/// A project that is linked.
///
/// # Contract
/// - No schema file has imports.
/// - Every named type has its mod path.
/// - The project or one of its dependencies declares each named type.
/// - Every dependency is a linked project.
/// - No named type is a service.
/// - Every sub-service is a service that the project or one of its dependencies declares.
/// - No service is a sub-service of itself.
/// - No type holds itself without a `box`.
/// - Every type has at least one finite value.
#[must_use]
#[derive(Clone, Eq, PartialEq, Hash, Debug)]
pub struct LinkedProject {
    project: Project,
}

impl LinkedProject {
    //! Construction

    /// Creates a new [LinkedProject].
    ///
    /// # Safety
    /// The `project` must keep the contract of a linked project.
    pub const unsafe fn new_unchecked(project: Project) -> Self {
        Self { project }
    }
}

impl LinkedProject {
    //! Conversions

    /// Converts the linked project to its project.
    pub fn into_project(self) -> Project {
        self.project
    }
}

impl Deref for LinkedProject {
    type Target = Project;

    fn deref(&self) -> &Self::Target {
        &self.project
    }
}
