use crate::LinkError;
use proto_packet_tree::{LinkedProject, Project, QualifiedName, TypeDec, WithTypeName};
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
        let mut declared: BTreeMap<QualifiedName, bool> = BTreeMap::default();
        for (mod_path, schema_file) in project.schema_files() {
            for type_dec in schema_file.type_decs() {
                let name: QualifiedName =
                    QualifiedName::from_parts(mod_path.to_ref(), type_dec.type_name());
                declared.insert(name, matches!(type_dec, TypeDec::Service(_)));
            }
        }
        declared
    }
}
