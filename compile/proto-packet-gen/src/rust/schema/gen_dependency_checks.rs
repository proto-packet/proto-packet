use crate::rust::{ProjectContext, RustGenerator};
use crate::{TypeLayout, named_types, used_types};
use proto_packet_tree::{LinkedProject, QualifiedName, TypeDec, TypeTag};
use std::collections::BTreeSet;

impl RustGenerator {
    //! Dependency Checks
    //!
    //! # Note
    //! - The code of a dependency is in another crate, which can be of another version of its schema.
    //! - The code of the project has the sizes, the levels and the kinds of its types.
    //! - So the crate doesn't compile when a type isn't stored the way its code was generated for.

    /// Generates the check of each type of a dependency that the `project` uses.
    ///
    /// # Note
    /// - A project that uses no types of a dependency has no checks.
    pub(crate) fn gen_dependency_checks(
        &self,
        project_context: &ProjectContext,
        project: &LinkedProject,
    ) -> Option<String> {
        let checks: Vec<String> = self
            .used_dependency_types(project)
            .into_iter()
            .map(|name: &QualifiedName| self.gen_dependency_check(project_context, name))
            .collect();
        if checks.is_empty() {
            return None;
        }
        Some(format!(
            "// The crate of each dependency must be generated from the same schema as this code.\n{}",
            checks.join("\n")
        ))
    }

    /// Gets the name of each type of a dependency that a type of the `project` names.
    fn used_dependency_types<'a>(&self, project: &'a LinkedProject) -> BTreeSet<&'a QualifiedName> {
        project
            .type_decs()
            .flat_map(|(_, type_dec): (QualifiedName, &TypeDec)| used_types(type_dec))
            .flat_map(named_types)
            .filter(|name: &&QualifiedName| project.type_mount(name.to_ref()).is_some())
            .collect()
    }

    /// Generates the check of the type of a dependency with the `name`.
    fn gen_dependency_check(
        &self,
        project_context: &ProjectContext,
        name: &QualifiedName,
    ) -> String {
        let type_tag: TypeTag = TypeTag::Named(name.clone());
        let size: Option<usize> = TypeLayout::new(project_context.layout(), &type_tag).value_size();
        let levels: Option<usize> = project_context.levels().named_levels(name.to_ref()).most();
        let is_never_zero: bool = project_context.layout().is_never_zero(&type_tag);
        let is_ordered_by_bytes: bool = project_context.layout().is_ordered_by_bytes(&type_tag);
        let is_plain: bool = project_context.plain_struct(name.to_ref()).is_some();
        format!(
            "const _: () = assert!({}::is_stored_as::<{}>({size:?}, {levels:?}, {is_never_zero}, \
             {is_ordered_by_bytes}, {is_plain}), \"`{name}` is from another version of its schema\");",
            Self::SUPPORT,
            self.rust_named_path(project_context, name.to_ref()),
        )
    }
}
