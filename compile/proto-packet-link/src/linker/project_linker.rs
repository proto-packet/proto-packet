use crate::{LinkError, LinkWarning};
use proto_packet_tree::{LinkedProject, Project, QualifiedName, TypeDec};
use std::collections::BTreeMap;

/// A linker of projects.
#[must_use]
#[non_exhaustive]
#[derive(Debug, Default)]
pub struct ProjectLinker;

impl ProjectLinker {
    //! Link

    /// Links the `project`. Returns the linked project & its warnings.
    ///
    /// # Note
    /// - The warnings are found as the project is linked, since they come from its names.
    pub fn link(
        &self,
        mut project: Project,
    ) -> Result<(LinkedProject, Vec<LinkWarning>), LinkError> {
        let declared: BTreeMap<QualifiedName, bool> = self.declared_names(&project);
        let mut warnings: Vec<LinkWarning> = Vec::default();
        for (mod_path, schema_file) in project.schema_files_mut() {
            warnings.extend(self.link_schema_file(&declared, mod_path, schema_file)?);
        }
        self.check_loops(&project)?;
        warnings.extend(self.deprecated_uses(&project));
        Ok((unsafe { LinkedProject::new_unchecked(project) }, warnings))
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
