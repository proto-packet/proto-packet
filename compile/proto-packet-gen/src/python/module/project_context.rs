use crate::{ProjectLayout, ProjectLevels, ServiceClients};
use proto_packet_tree::LinkedProject;

/// What the generator knows about a project.
#[must_use]
#[derive(Debug)]
pub(crate) struct ProjectContext<'a> {
    project: &'a LinkedProject,
    layout: ProjectLayout,
    levels: ProjectLevels,
    clients: ServiceClients,
}

impl<'a> ProjectContext<'a> {
    //! Construction

    /// Creates a new [ProjectContext].
    pub(crate) fn new(project: &'a LinkedProject) -> Self {
        Self {
            project,
            layout: ProjectLayout::new(project),
            levels: ProjectLevels::new(project),
            clients: ServiceClients::new(project),
        }
    }
}

impl<'a> ProjectContext<'a> {
    //! Properties

    /// Gets the project.
    pub(crate) const fn project(&self) -> &'a LinkedProject {
        self.project
    }

    /// Gets the layout of the types.
    pub(crate) const fn layout(&self) -> &ProjectLayout {
        &self.layout
    }

    /// Gets the levels of the types.
    pub(crate) const fn levels(&self) -> &ProjectLevels {
        &self.levels
    }

    /// Gets the services with a client.
    pub(crate) const fn clients(&self) -> &ServiceClients {
        &self.clients
    }
}
