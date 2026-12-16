use crate::{StructOrder, named_type_by_value};
use proto_packet_tree::{LinkedProject, QualifiedName, Struct, StructField, WithTypeTag};
use std::collections::{BTreeMap, BTreeSet};

/// The types of the dependencies that the layout of each struct of a project depends on.
///
/// # Note
/// - A struct depends on the types it holds by value, and on those of the structs it holds.
/// - The code of the struct has the offsets of its fields, so it has the sizes of those types.
#[must_use]
#[derive(Clone, Debug, Default)]
pub(crate) struct StructDependencies {
    types: BTreeMap<QualifiedName, BTreeSet<QualifiedName>>,
}

impl StructDependencies {
    //! Construction

    /// Creates the [StructDependencies] of the linked `project`.
    ///
    /// # Note
    /// - A struct in a loop is variable-size, so its size depends on no type.
    pub(crate) fn new(project: &LinkedProject) -> Self {
        let mut dependencies: Self = Self::default();
        if project.mounts().next().is_none() {
            return dependencies;
        }
        let order: StructOrder<'_> = StructOrder::new(project);
        for (name, structure) in order.structs() {
            if project.type_mount(name.to_ref()).is_none() {
                let types: BTreeSet<QualifiedName> = dependencies.types_of(project, structure);
                dependencies.types.insert(name.clone(), types);
            }
        }
        dependencies
    }

    /// Gets the types the `structure` depends on, after the structs it holds were added.
    fn types_of(&self, project: &LinkedProject, structure: &Struct) -> BTreeSet<QualifiedName> {
        let mut types: BTreeSet<QualifiedName> = BTreeSet::default();
        for field in structure.fields() {
            let field: &StructField = field;
            let Some(name) = named_type_by_value(field.type_tag()) else {
                continue;
            };
            if project.type_mount(name.to_ref()).is_some() {
                types.insert(name.clone());
            } else {
                types.extend(self.types(name).cloned());
            }
        }
        types
    }
}

impl StructDependencies {
    //! Properties

    /// Gets the names of the types that the struct with the `name` depends on.
    pub(crate) fn types(&self, name: &QualifiedName) -> impl Iterator<Item = &QualifiedName> {
        self.types.get(name).into_iter().flatten()
    }
}
