use crate::LinkError;
use proto_packet_tree::{LinkedProject, Project, QualifiedName, TypeDec, WithTypeName};
use std::collections::BTreeSet;

/// A linker of projects.
#[must_use]
#[non_exhaustive]
#[derive(Debug, Default)]
pub struct ProjectLinker;

impl ProjectLinker {
    //! Link

    /// Links the `project`.
    pub fn link(&self, mut project: Project) -> Result<LinkedProject, LinkError> {
        let declared: BTreeSet<QualifiedName> = self.declared_names(&project);
        let services: BTreeSet<QualifiedName> = self.service_names(&project);
        for (mod_path, schema_file) in project.schema_files_mut() {
            self.link_schema_file(&declared, &services, mod_path, schema_file)?;
        }
        self.check_loops(&project)?;
        Ok(unsafe { LinkedProject::new_unchecked(project) })
    }

    /// Gets the name of each type the `project` declares.
    fn declared_names(&self, project: &Project) -> BTreeSet<QualifiedName> {
        let mut declared: BTreeSet<QualifiedName> = BTreeSet::default();
        for (mod_path, schema_file) in project.schema_files() {
            for type_dec in schema_file.type_decs() {
                declared.insert(QualifiedName::from_parts(
                    mod_path.to_ref(),
                    type_dec.type_name(),
                ));
            }
        }
        declared
    }

    /// Gets the name of each service the `project` declares.
    fn service_names(&self, project: &Project) -> BTreeSet<QualifiedName> {
        let mut services: BTreeSet<QualifiedName> = BTreeSet::default();
        for (mod_path, schema_file) in project.schema_files() {
            for type_dec in schema_file.type_decs() {
                if let TypeDec::Service(service) = type_dec {
                    services.insert(QualifiedName::from_parts(
                        mod_path.to_ref(),
                        service.type_name(),
                    ));
                }
            }
        }
        services
    }
}
