use crate::Project;
#[cfg(debug_assertions)]
use crate::{SchemaFile, TypeDec, TypeTag, WithTypeTag};
use std::ops::Deref;

/// A project that is linked.
///
/// # Contract
/// - No schema file has imports.
/// - Every named type has its mod path.
/// - Every sub-service name has its mod path.
/// - Every dependency is a linked project.
/// - Each named type in a schema file of the project is declared by the project or a direct
///   dependency.
/// - Each named type in a dependency file is declared by the project or one of its dependencies.
/// - No named type is a service.
/// - Each sub-service in a schema file of the project is a service declared by the project or a
///   direct dependency.
/// - Each sub-service in a dependency file is a service declared by the project or one of its
///   dependencies.
/// - No service is in a cycle of sub-services.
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
    pub unsafe fn new_unchecked(project: Project) -> Self {
        #[cfg(debug_assertions)]
        debug_assert!(has_linked_names(&project));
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

#[cfg(debug_assertions)]
/// Checks that every schema file has no imports and every named type and sub-service has a mod
/// path.
fn has_linked_names(project: &Project) -> bool {
    project
        .schema_files()
        .all(|(_, file): (_, &SchemaFile)| file_has_linked_names(file))
        && project
            .dependency_files()
            .all(|(_, file)| file_has_linked_names(file.schema_file()))
}

#[cfg(debug_assertions)]
/// Checks that the `file` has no imports and every named type and sub-service has a mod path.
fn file_has_linked_names(file: &SchemaFile) -> bool {
    file.imports().is_empty() && file.type_decs().iter().all(type_dec_has_linked_names)
}

#[cfg(debug_assertions)]
/// Checks that every named type and sub-service in the `type_dec` has a mod path.
fn type_dec_has_linked_names(type_dec: &TypeDec) -> bool {
    match type_dec {
        TypeDec::Struct(structure) => structure
            .fields()
            .iter()
            .all(|field| type_tag_has_mod_paths(field.type_tag())),
        TypeDec::Message(message) => message
            .fields()
            .iter()
            .all(|field| type_tag_has_mod_paths(field.type_tag())),
        TypeDec::Enum(_) => true,
        TypeDec::Variant(variant) => variant
            .cases()
            .iter()
            .filter_map(|case| case.type_tag())
            .all(type_tag_has_mod_paths),
        TypeDec::Service(service) => {
            service.calls().iter().all(|call| {
                type_tag_has_mod_paths(call.request()) && type_tag_has_mod_paths(call.response())
            }) && service
                .sub_services()
                .iter()
                .all(|sub_service| sub_service.service_name().mod_path().is_some())
        }
    }
}

#[cfg(debug_assertions)]
/// Checks that every named type in the `type_tag` has a mod path.
fn type_tag_has_mod_paths(type_tag: &TypeTag) -> bool {
    match type_tag {
        TypeTag::Named(name) => name.mod_path().is_some(),
        TypeTag::List { base }
        | TypeTag::Array { base, .. }
        | TypeTag::Set { base }
        | TypeTag::Option { base } => type_tag_has_mod_paths(base),
        TypeTag::Map { key, value } => type_tag_has_mod_paths(key) && type_tag_has_mod_paths(value),
        TypeTag::General(_)
        | TypeTag::Integer(_)
        | TypeTag::Float(_)
        | TypeTag::Fixed(_)
        | TypeTag::Probability(_)
        | TypeTag::Time(_) => true,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        FieldName, ModPath, QualifiedName, SchemaFile, Struct, StructField, TypeDec, TypeName,
        TypeTag,
    };

    #[test]
    fn linked_project_deref_and_into_project() {
        let mut project: Project = Project::default();
        let mut file: SchemaFile = SchemaFile::default();
        let mut structure: Struct = Struct::new(TypeName::new("Order").unwrap());
        structure
            .add_field(StructField::new(
                FieldName::new("item").unwrap(),
                TypeTag::from(QualifiedName::new("shop.Item").unwrap()),
            ))
            .unwrap();
        file.add_type_dec(TypeDec::from(structure)).unwrap();
        project
            .add_schema_file(ModPath::new("shop").unwrap(), file)
            .unwrap();

        // SAFETY: The schema file has no imports and all named types have mod paths.
        let linked: LinkedProject = unsafe { LinkedProject::new_unchecked(project.clone()) };
        assert!(linked.schema_file_with_mod_path("shop").is_some());
        assert_eq!(linked.into_project(), project);
    }

    #[cfg(debug_assertions)]
    #[test]
    #[should_panic]
    fn debug_assert_rejects_imports() {
        use crate::Import;

        let mut project: Project = Project::default();
        let mut file: SchemaFile = SchemaFile::default();
        file.add_import(Import::new(
            ModPath::new("core").unwrap().to_ref(),
            TypeName::new("Id").unwrap().to_ref(),
        ))
        .unwrap();
        project
            .add_schema_file(ModPath::new("shop").unwrap(), file)
            .unwrap();
        // SAFETY: Intentionally testing the debug assertion on a broken contract.
        let _ = unsafe { LinkedProject::new_unchecked(project) };
    }

    #[cfg(debug_assertions)]
    #[test]
    #[should_panic]
    fn debug_assert_rejects_unqualified_type_tag() {
        let mut project: Project = Project::default();
        let mut file: SchemaFile = SchemaFile::default();
        let mut structure: Struct = Struct::new(TypeName::new("Order").unwrap());
        structure
            .add_field(StructField::new(
                FieldName::new("item").unwrap(),
                TypeTag::from(QualifiedName::new("Item").unwrap()),
            ))
            .unwrap();
        file.add_type_dec(TypeDec::from(structure)).unwrap();
        project
            .add_schema_file(ModPath::new("shop").unwrap(), file)
            .unwrap();
        // SAFETY: Intentionally testing the debug assertion on a broken contract.
        let _ = unsafe { LinkedProject::new_unchecked(project) };
    }
}
