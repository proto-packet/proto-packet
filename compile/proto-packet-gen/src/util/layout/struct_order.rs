use crate::post_order;
use proto_packet_tree::{
    LinkedProject, QualifiedName, Struct, StructField, TypeDec, TypeTag, WithTypeTag,
};
use std::collections::BTreeMap;

/// The structs of a linked project, in an order where a struct comes after the structs it holds.
///
/// # Note
/// - A struct holds the struct of a field, & the base struct of an array or an option field.
/// - A list or a map isn't followed, since its elements aren't part of the struct that holds it.
/// - Only structs are in the order, & only the fields of a struct are followed.
/// - A struct in a loop comes before one of the structs it holds.
#[must_use]
#[derive(Clone, Debug)]
pub(crate) struct StructOrder<'a> {
    structs: Vec<(QualifiedName, &'a Struct)>,
}

impl<'a> StructOrder<'a> {
    //! Construction

    /// Creates the order of the structs of the linked `project`.
    pub(crate) fn new(project: &'a LinkedProject) -> Self {
        let structs: Vec<(QualifiedName, &'a Struct)> = Self::project_structs(project);
        let held: Vec<Vec<usize>> = Self::held_indexes(structs.as_slice());
        let mut slots: Vec<Option<(QualifiedName, &'a Struct)>> =
            structs.into_iter().map(Some).collect();
        Self {
            structs: post_order(held.as_slice())
                .into_iter()
                .filter_map(|index: usize| slots[index].take())
                .collect(),
        }
    }

    /// Gets each struct of the `project` with its name.
    fn project_structs(project: &'a LinkedProject) -> Vec<(QualifiedName, &'a Struct)> {
        project
            .type_decs()
            .filter_map(
                |(name, type_dec): (QualifiedName, &'a TypeDec)| match type_dec {
                    TypeDec::Struct(structure) => Some((name, structure)),
                    _ => None,
                },
            )
            .collect()
    }

    /// Gets the indexes of the structs each of the `structs` holds.
    fn held_indexes(structs: &[(QualifiedName, &Struct)]) -> Vec<Vec<usize>> {
        let index_of: BTreeMap<&str, usize> = structs
            .iter()
            .enumerate()
            .map(|(index, (name, _)): (usize, &(QualifiedName, &Struct))| (name.value(), index))
            .collect();
        structs
            .iter()
            .map(|(_, structure): &(QualifiedName, &Struct)| {
                structure
                    .fields()
                    .iter()
                    .filter_map(|field: &StructField| Self::held_name(field.type_tag()))
                    .filter_map(|name: &QualifiedName| index_of.get(name.value()).copied())
                    .collect()
            })
            .collect()
    }

    /// Gets the name of the struct a value of the `type_tag` holds.
    fn held_name(type_tag: &TypeTag) -> Option<&QualifiedName> {
        match type_tag {
            TypeTag::Named(name) => Some(name),
            TypeTag::Array { base, .. } | TypeTag::Option { base } => Self::held_name(base),
            TypeTag::General(_)
            | TypeTag::Integer(_)
            | TypeTag::Float(_)
            | TypeTag::Time(_)
            | TypeTag::List { .. }
            | TypeTag::Set { .. }
            | TypeTag::Map { .. } => None,
        }
    }
}

impl<'a> StructOrder<'a> {
    //! Properties

    /// Gets the structs with their names, in the order.
    pub(crate) fn structs(&self) -> &[(QualifiedName, &'a Struct)] {
        self.structs.as_slice()
    }
}
