use proto_packet_tree::{
    Project, QualifiedName, Struct, StructField, TypeDec, TypeTag, WithTypeName, WithTypeTag,
};
use std::collections::BTreeMap;

/// The structs of a linked project, in an order where a struct comes after the structs it holds.
///
/// # Note
/// - A struct holds the struct of a field & the struct of the elements of an array field.
/// - A list or a map isn't followed, since its elements aren't part of the struct that holds it.
/// - A message isn't a struct, so it isn't in the order & a field of a message isn't followed.
/// - A struct in a loop comes before one of the structs it holds.
#[must_use]
#[derive(Clone, Debug)]
pub(crate) struct StructOrder<'a> {
    structs: Vec<(QualifiedName, &'a Struct)>,
}

impl<'a> StructOrder<'a> {
    //! Construction

    /// Creates the order of the structs of the linked `project`.
    ///
    /// # Note
    /// - This is a depth-first search, where a struct is added after the structs it holds.
    /// - The search isn't recursive, so a long chain of structs can't overflow the stack.
    pub(crate) fn new(project: &'a Project) -> Self {
        let structs: Vec<Option<(QualifiedName, &'a Struct)>> = Self::project_structs(project);
        let held: Vec<Vec<usize>> = Self::held_indexes(structs.as_slice());
        Self {
            structs: Self::order(structs, held.as_slice()),
        }
    }

    /// Gets each struct of the `project` with its name.
    fn project_structs(project: &'a Project) -> Vec<Option<(QualifiedName, &'a Struct)>> {
        let mut structs: Vec<Option<(QualifiedName, &Struct)>> = Vec::default();
        for (mod_path, schema_file) in project.schema_files() {
            for type_dec in schema_file.type_decs() {
                if let TypeDec::Struct(structure) = type_dec {
                    let name: QualifiedName =
                        QualifiedName::from_parts(mod_path.to_ref(), type_dec.type_name());
                    structs.push(Some((name, structure)));
                }
            }
        }
        structs
    }

    /// Orders the `structs`, where the `held` indexes of a struct are the structs it holds.
    fn order(
        mut structs: Vec<Option<(QualifiedName, &'a Struct)>>,
        held: &[Vec<usize>],
    ) -> Vec<(QualifiedName, &'a Struct)> {
        let mut is_seen: Vec<bool> = vec![false; structs.len()];
        let mut next: Vec<usize> = vec![0; structs.len()];
        let mut path: Vec<usize> = Vec::default();
        let mut order: Vec<(QualifiedName, &Struct)> = Vec::with_capacity(structs.len());
        for root in 0..structs.len() {
            if is_seen[root] {
                continue;
            }
            is_seen[root] = true;
            path.push(root);
            while let Some(index) = path.last().copied() {
                match held[index].get(next[index]).copied() {
                    Some(held_index) => {
                        next[index] += 1;
                        if !is_seen[held_index] {
                            is_seen[held_index] = true;
                            path.push(held_index);
                        }
                    }
                    None => {
                        order.extend(structs[index].take());
                        path.pop();
                    }
                }
            }
        }
        order
    }

    /// Gets the indexes of the structs each of the `structs` holds.
    fn held_indexes(structs: &[Option<(QualifiedName, &Struct)>]) -> Vec<Vec<usize>> {
        let index_of: BTreeMap<&str, usize> = structs
            .iter()
            .flatten()
            .enumerate()
            .map(|(index, (name, _))| (name.value(), index))
            .collect();
        structs
            .iter()
            .flatten()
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
