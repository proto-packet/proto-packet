use crate::csharp::{CSharpContext, CSharpGenerator, Namespaces};
use crate::{GenError, ProjectLayout, ServiceClients, StructDependencies};
use proto_packet_tree::{LinkedProject, QualifiedName, TypeDec};
use std::collections::BTreeMap;

impl CSharpGenerator {
    //! Create Context

    /// Creates what the generator knows about the linked `project`.
    ///
    /// # Errors
    /// - The namespaces of the project conflict. (see [Self::namespaces])
    pub(crate) fn create_context(
        &self,
        project: &LinkedProject,
    ) -> Result<CSharpContext, GenError> {
        let namespaces: Namespaces = self.namespaces(project)?;
        let type_idents: BTreeMap<QualifiedName, String> = project
            .all_type_decs()
            .map(|(name, type_dec): (QualifiedName, &TypeDec)| {
                (name, self.type_ident(type_dec).to_string())
            })
            .collect();
        Ok(CSharpContext::new(
            namespaces,
            type_idents,
            ProjectLayout::new(project),
            StructDependencies::new(project),
            ServiceClients::new(project),
        ))
    }
}
