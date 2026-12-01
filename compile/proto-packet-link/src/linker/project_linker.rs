use crate::LinkError;
use proto_packet_tree::{LinkedProject, Project, QualifiedName, TypeDec};
use std::collections::BTreeMap;

/// A linker of projects.
#[must_use]
#[non_exhaustive]
#[derive(Debug, Default)]
pub struct ProjectLinker;

impl ProjectLinker {
    //! Link

    /// Links the `project`.
    pub fn link(&self, mut project: Project) -> Result<LinkedProject, LinkError> {
        let declared: BTreeMap<QualifiedName, bool> = self.declared_names(&project);
        for (mod_path, schema_file) in project.schema_files_mut() {
            self.link_schema_file(&declared, mod_path, schema_file)?;
        }
        self.check_loops(&project)?;
        Ok(unsafe { LinkedProject::new_unchecked(project) })
    }

    /// Gets the name of each type the `project` declares, & whether the type is a service.
    fn declared_names(&self, project: &Project) -> BTreeMap<QualifiedName, bool> {
        project
            .type_decs()
            .map(|(name, type_dec): (QualifiedName, &TypeDec)| {
                (name, matches!(type_dec, TypeDec::Service(_)))
            })
            .collect()
    }
}
