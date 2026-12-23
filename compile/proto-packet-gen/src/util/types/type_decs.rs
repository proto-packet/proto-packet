use proto_packet_tree::{
    LinkedProject, MessageField, QualifiedName, SchemaFile, ServiceCall, StructField, SubService,
    TypeDec, TypeTag, VariantCase, WithDeprecated, WithTypeTag,
};
use std::collections::BTreeSet;

/// Gets the type tag of each field or case of the `type_dec`, and if the member is boxed.
///
/// # Note
/// - A case without a value has no type tag, so it isn't there.
/// - An enum or a service holds no values, so it has none.
pub(crate) fn member_types(type_dec: &TypeDec) -> Vec<(&TypeTag, bool)> {
    match type_dec {
        TypeDec::Struct(structure) => structure
            .fields()
            .iter()
            .map(|field: &StructField| (field.type_tag(), field.is_boxed()))
            .collect(),
        TypeDec::Message(message) => message
            .fields()
            .iter()
            .map(|field: &MessageField| (field.type_tag(), field.is_boxed()))
            .collect(),
        TypeDec::Variant(variant) => variant
            .cases()
            .iter()
            .filter_map(|case: &VariantCase| Some((case.type_tag()?, case.is_boxed())))
            .collect(),
        TypeDec::Enum(_) | TypeDec::Service(_) => Vec::default(),
    }
}

/// Gets the type tags the members and the calls of the `type_dec` use.
///
/// # Note
/// - The type tags of a call are its request's and its response's.
pub(crate) fn used_types(type_dec: &TypeDec) -> Vec<&TypeTag> {
    match type_dec {
        TypeDec::Service(service) => service
            .calls()
            .iter()
            .flat_map(|call: &ServiceCall| [call.request(), call.response()])
            .collect(),
        TypeDec::Struct(_) | TypeDec::Message(_) | TypeDec::Enum(_) | TypeDec::Variant(_) => {
            member_types(type_dec)
                .into_iter()
                .map(|(type_tag, _): (&TypeTag, bool)| type_tag)
                .collect()
        }
    }
}

/// Gets the names of the services of the sub-services of the `type_dec`.
///
/// # Note
/// - Only a service has sub-services.
pub(crate) fn used_services(type_dec: &TypeDec) -> Vec<&QualifiedName> {
    match type_dec {
        TypeDec::Service(service) => service
            .sub_services()
            .iter()
            .map(SubService::service_name)
            .collect(),
        TypeDec::Struct(_) | TypeDec::Message(_) | TypeDec::Enum(_) | TypeDec::Variant(_) => {
            Vec::default()
        }
    }
}

/// Checks if a field, a case, a call or a sub-service of the `type_dec` is deprecated.
pub(crate) fn has_deprecated_member(type_dec: &TypeDec) -> bool {
    match type_dec {
        TypeDec::Struct(structure) => structure.fields().iter().any(WithDeprecated::is_deprecated),
        TypeDec::Message(message) => message.fields().iter().any(WithDeprecated::is_deprecated),
        TypeDec::Enum(enumeration) => enumeration
            .cases()
            .iter()
            .any(WithDeprecated::is_deprecated),
        TypeDec::Variant(variant) => variant.cases().iter().any(WithDeprecated::is_deprecated),
        TypeDec::Service(service) => {
            service.calls().iter().any(WithDeprecated::is_deprecated)
                || service
                    .sub_services()
                    .iter()
                    .any(WithDeprecated::is_deprecated)
        }
    }
}

/// Gets the types of the `schema_file` that have values, which are all but its services.
pub(crate) fn value_type_decs(schema_file: &SchemaFile) -> impl Iterator<Item = &TypeDec> {
    schema_file
        .type_decs()
        .iter()
        .filter(|type_dec: &&TypeDec| !matches!(type_dec, TypeDec::Service(_)))
}

/// Gets the names of the types of the `project` and its dependencies that the `is_found` fn finds.
///
/// # Note
/// - The `is_found` fn gets the names found so far, since a type can be found by those it holds.
/// - A type can hold one declared after it, so the types are gone through until none is found.
pub(crate) fn fixed_point_names<F>(project: &LinkedProject, is_found: F) -> BTreeSet<QualifiedName>
where
    F: Fn(&BTreeSet<QualifiedName>, &TypeDec) -> bool,
{
    let mut names: BTreeSet<QualifiedName> = BTreeSet::default();
    loop {
        let mut is_added: bool = false;
        for (name, type_dec) in project.all_type_decs() {
            if !names.contains(&name) && is_found(&names, type_dec) {
                is_added |= names.insert(name);
            }
        }
        if !is_added {
            return names;
        }
    }
}
