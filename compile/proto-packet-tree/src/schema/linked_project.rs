use crate::{
    DependencyFile, MessageField, ModPath, Project, SchemaFile, ServiceCall, StructField,
    SubService, TypeDec, TypeTag, VariantCase, WithTypeTag,
};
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
/// - Each named type in a dependency file is declared by a dependency.
/// - No named type is a service.
/// - Each sub-service in a schema file of the project is a service declared by the project or a
///   direct dependency.
/// - Each sub-service in a dependency file is a service declared by a dependency.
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

/// Checks that every schema file has no imports and every named type and sub-service has a mod
/// path.
fn has_linked_names(project: &Project) -> bool {
    project
        .schema_files()
        .all(|(_, file): (&ModPath, &SchemaFile)| file_has_linked_names(file))
        && project
            .dependency_files()
            .all(|(_, file): (&ModPath, &DependencyFile)| file_has_linked_names(file.schema_file()))
}

/// Checks that the `file` has no imports and every named type and sub-service has a mod path.
fn file_has_linked_names(file: &SchemaFile) -> bool {
    file.imports().is_empty() && file.type_decs().iter().all(type_dec_has_linked_names)
}

/// Checks that every named type and sub-service in the `type_dec` has a mod path.
fn type_dec_has_linked_names(type_dec: &TypeDec) -> bool {
    match type_dec {
        TypeDec::Struct(structure) => structure
            .fields()
            .iter()
            .all(|field: &StructField| type_tag_has_mod_paths(field.type_tag())),
        TypeDec::Message(message) => message
            .fields()
            .iter()
            .all(|field: &MessageField| type_tag_has_mod_paths(field.type_tag())),
        TypeDec::Enum(_) => true,
        TypeDec::Variant(variant) => variant
            .cases()
            .iter()
            .filter_map(VariantCase::type_tag)
            .all(type_tag_has_mod_paths),
        TypeDec::Service(service) => {
            service.calls().iter().all(|call: &ServiceCall| {
                type_tag_has_mod_paths(call.request()) && type_tag_has_mod_paths(call.response())
            }) && service
                .sub_services()
                .iter()
                .all(|sub_service: &SubService| sub_service.service_name().mod_path().is_some())
        }
    }
}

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
        Import, Message, Service, Struct, Variant, call_name, case_name, field_name, mod_name,
        mod_path, qualified_name, tag, type_name,
    };
    use std::num::NonZeroU32;

    /// Creates a struct, message, variant and service with two members each.
    fn type_decs(first: &TypeTag, second: &TypeTag, service_name: &str) -> [TypeDec; 4] {
        let mut structure: Struct = Struct::new(type_name("Struct"));
        let mut message: Message = Message::new(type_name("Message"));
        let mut variant: Variant = Variant::new(type_name("Variant"));
        let members: [(&str, &str, u16, &TypeTag); 2] =
            [("a", "A", 1, first), ("b", "B", 2, second)];
        for (field, case, number, type_tag) in members {
            structure
                .add_field(StructField::new(field_name(field), type_tag.clone()))
                .expect("the field is new");
            message
                .add_field(MessageField::new(
                    field_name(field),
                    type_tag.clone(),
                    tag(number),
                ))
                .expect("the field is new");
            variant
                .add_case(VariantCase::new(
                    case_name(case),
                    Some(type_tag.clone()),
                    tag(number),
                ))
                .expect("the case is new");
        }
        let mut service: Service = Service::new(type_name("Service"));
        service
            .add_call(ServiceCall::new(
                call_name("a"),
                first.clone(),
                second.clone(),
            ))
            .expect("the call is new");
        service
            .add_sub_service(SubService::new(
                call_name("b"),
                qualified_name(service_name),
            ))
            .expect("the sub-service is new");
        [
            TypeDec::from(structure),
            TypeDec::from(message),
            TypeDec::from(variant),
            TypeDec::from(service),
        ]
    }

    /// Creates a project whose last type is the `type_dec`.
    fn project(type_dec: TypeDec) -> Project {
        let mut file: SchemaFile = SchemaFile::default();
        file.add_type_dec(TypeDec::from(Struct::new(type_name("First"))))
            .expect("the type is new");
        file.add_type_dec(type_dec).expect("the type is new");
        let mut project: Project = Project::default();
        project
            .add_schema_file(mod_path("empty"), SchemaFile::default())
            .expect("the mod path is new");
        project
            .add_schema_file(mod_path("shop"), file)
            .expect("the mod path is new");
        project
    }

    fn project_with_import() -> Project {
        let mut file: SchemaFile = SchemaFile::default();
        file.add_import(Import::new(
            mod_path("core").to_ref(),
            type_name("Id").to_ref(),
        ))
        .expect("the import is new");
        let mut project: Project = Project::default();
        project
            .add_schema_file(mod_path("shop"), file)
            .expect("the mod path is new");
        project
    }

    #[test]
    fn finds_names_without_a_mod_path() {
        let test_cases: [(&str, &str, &str, [bool; 4]); 4] = [
            ("shop.Item", "shop.Item", "shop.Admin", [true; 4]),
            ("Item", "shop.Item", "shop.Admin", [false; 4]),
            ("shop.Item", "Item", "shop.Admin", [false; 4]),
            ("shop.Item", "shop.Item", "Admin", [true, true, true, false]),
        ];
        for (first, second, service_name, expected) in test_cases {
            let [first, second]: [TypeTag; 2] =
                [first, second].map(|name: &str| TypeTag::from(qualified_name(name)));
            let actual: [bool; 4] = type_decs(&first, &second, service_name)
                .map(|type_dec: TypeDec| has_linked_names(&project(type_dec)));
            assert_eq!(actual, expected, "{first} {second} {service_name}");
        }
    }

    #[test]
    fn finds_names_inside_a_type() {
        let linked: TypeTag = TypeTag::from(qualified_name("shop.Item"));
        let unlinked: TypeTag = TypeTag::from(qualified_name("Item"));
        let len: NonZeroU32 = NonZeroU32::new(3).expect("the length isn't 0");
        let test_cases: [TypeTag; 6] = [
            unlinked.clone().to_list(),
            unlinked.clone().to_array(len),
            unlinked.clone().to_set(),
            unlinked.clone().to_option(),
            TypeTag::map(linked.clone(), unlinked.clone()),
            TypeTag::map(unlinked, linked.clone()),
        ];
        for type_tag in test_cases {
            assert!(!type_tag_has_mod_paths(&type_tag), "{type_tag}");
        }
        assert!(type_tag_has_mod_paths(&TypeTag::map(
            linked.clone(),
            linked
        )));
    }

    #[test]
    fn finds_imports() {
        assert!(!has_linked_names(&project_with_import()));

        let dependency: LinkedProject = LinkedProject {
            project: project_with_import(),
        };
        let mut project: Project = Project::default();
        project
            .add_dependency(mod_name("core"), dependency)
            .expect("the mount is new");
        assert!(!has_linked_names(&project));
    }

    #[cfg(debug_assertions)]
    #[test]
    #[should_panic(expected = "has_linked_names")]
    fn rejects_a_project_that_is_not_linked() {
        let _ = unsafe { LinkedProject::new_unchecked(project_with_import()) };
    }
}
