use crate::{LinkError, LinkWarning};
use proto_packet_tree::{DependencyFile, LinkedProject, Project, QualifiedName, TypeDec};
use std::collections::BTreeMap;

/// A linker of projects.
#[must_use]
#[non_exhaustive]
#[derive(Debug, Default)]
pub struct ProjectLinker;

impl ProjectLinker {
    //! Link

    /// Links the `project`. Returns the linked project and its warnings.
    ///
    /// # Note
    /// - The dependencies of the project are linked already, so only its own schema files are.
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

    /// Gets the name of each type the `project` can name, and whether the type is a service.
    ///
    /// # Note
    /// - The types are its own and those of the dependencies it lists.
    fn declared_names(&self, project: &Project) -> BTreeMap<QualifiedName, bool> {
        project
            .all_type_decs()
            .filter(|(name, _): &(QualifiedName, &TypeDec)| self.is_nameable(project, name))
            .map(|(name, type_dec): (QualifiedName, &TypeDec)| {
                (name, matches!(type_dec, TypeDec::Service(_)))
            })
            .collect()
    }

    /// Checks if the `project` can name the type with the `name`.
    ///
    /// # Note
    /// - A type of a dependency of a dependency can't be named.
    fn is_nameable(&self, project: &Project, name: &QualifiedName) -> bool {
        name.mod_path()
            .and_then(|mod_path| project.dependency_file_with_mod_path(mod_path.value()))
            .is_none_or(DependencyFile::is_direct)
    }
}
