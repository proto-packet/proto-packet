use crate::{ServiceClients, named_types, used_types};
use proto_packet_tree::{ModPathRef, QualifiedName, SchemaFile, SubService, TypeDec};
use std::collections::BTreeSet;

/// Gets the names of the types of other schema files that the `schema_file` uses.
///
/// # Note
/// - The `schema_file` is linked and has the `mod_path`.
pub(crate) fn imported_types<'a>(
    mod_path: ModPathRef<'_>,
    schema_file: &'a SchemaFile,
) -> BTreeSet<&'a QualifiedName> {
    schema_file
        .type_decs()
        .iter()
        .flat_map(used_types)
        .flat_map(named_types)
        .filter(|name: &&QualifiedName| {
            name.mod_path()
                .is_some_and(|other: ModPathRef<'_>| other != mod_path)
        })
        .collect()
}

/// Gets the names of the services of other schema files whose clients the `schema_file` uses.
///
/// # Note
/// - The `schema_file` is linked and has the `mod_path`.
/// - The client of a service uses those of its sub-services.
pub(crate) fn imported_services<'a>(
    mod_path: ModPathRef<'_>,
    schema_file: &'a SchemaFile,
    clients: &ServiceClients,
) -> BTreeSet<&'a QualifiedName> {
    schema_file
        .type_decs()
        .iter()
        .filter_map(|type_dec: &TypeDec| match type_dec {
            TypeDec::Service(service) => Some(clients.sub_services(service)),
            _ => None,
        })
        .flatten()
        .map(SubService::service_name)
        .filter(|name: &&QualifiedName| {
            name.mod_path()
                .is_some_and(|other: ModPathRef<'_>| other != mod_path)
        })
        .collect()
}

/// Gets the mod paths of the other schema files whose types or clients the `schema_file` uses.
///
/// # Note
/// - The `schema_file` is linked and has the `mod_path`.
pub(crate) fn imported_mod_paths<'a>(
    mod_path: ModPathRef<'_>,
    schema_file: &'a SchemaFile,
    clients: &ServiceClients,
) -> BTreeSet<ModPathRef<'a>> {
    imported_types(mod_path, schema_file)
        .into_iter()
        .chain(imported_services(mod_path, schema_file, clients))
        .filter_map(|name: &'a QualifiedName| name.mod_path())
        .collect()
}
