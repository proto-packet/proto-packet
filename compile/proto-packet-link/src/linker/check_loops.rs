use crate::{LinkError, ProjectLinker};
use proto_packet_tree::{
    ModPath, Project, QualifiedName, TypeDec, TypeTag, WithTypeName, WithTypeTag,
};
use std::collections::BTreeMap;

/// A type declaration of a project, with the mod path of its schema file & its name.
struct ProjectType<'a> {
    mod_path: &'a ModPath,
    name: QualifiedName,
    type_dec: &'a TypeDec,
}

impl ProjectLinker {
    //! Loops
    //!
    //! # Note
    //! - A loop of types needs a boxed field or case, or a type of the loop would have no size.
    //! - A loop of types needs a way to end, or a value of the loop would never end.
    //! - An option ends a loop, as does a case of a variant that isn't part of the loop.
    //! - An array always has elements, so a field of an array holds the base type of the array.
    //! - A list or a map can be empty, so it isn't part of a loop.
    //! - An option has the place of its base type even when it is absent, so it holds its base.

    /// Checks the loops of types in the linked `project`.
    pub(crate) fn check_loops(&self, project: &Project) -> Result<(), LinkError> {
        let types: Vec<ProjectType<'_>> = self.project_types(project);
        let unboxed: Vec<Vec<usize>> =
            self.held_indexes(&types, Self::unboxed_type_tags, Self::held_name);
        if let Some((mod_path, qualified_names)) = self.find_loop(&types, &unboxed) {
            return Err(LinkError::TypeLoop {
                mod_path,
                qualified_names,
            });
        }
        let endless: Vec<Vec<usize>> = self.endless_indexes(&types);
        if let Some((mod_path, qualified_names)) = self.find_loop(&types, &endless) {
            return Err(LinkError::RequiredLoop {
                mod_path,
                qualified_names,
            });
        }
        Ok(())
    }

    /// Gets each type declaration of the `project`.
    fn project_types<'a>(&self, project: &'a Project) -> Vec<ProjectType<'a>> {
        let mut types: Vec<ProjectType<'a>> = Vec::default();
        for (mod_path, schema_file) in project.schema_files() {
            for type_dec in schema_file.type_decs() {
                let name: QualifiedName =
                    QualifiedName::from_parts(mod_path.to_ref(), type_dec.type_name());
                types.push(ProjectType {
                    mod_path,
                    name,
                    type_dec,
                });
            }
        }
        types
    }

    /// Gets the type tag of each field or each case of the `type_dec` that isn't boxed.
    ///
    /// # Note
    /// - A service holds no values, so it holds no types.
    fn unboxed_type_tags<'a>(&self, type_dec: &'a TypeDec) -> Vec<&'a TypeTag> {
        match type_dec {
            TypeDec::Struct(structure) => self.unboxed(structure.fields()),
            TypeDec::Message(message) => self.unboxed(message.fields()),
            TypeDec::Enum(_) | TypeDec::Service(_) => Vec::default(),
            TypeDec::Variant(variant) => self.unboxed(variant.cases()),
        }
    }

    /// Gets the type tag of each of the `members` that isn't boxed.
    fn unboxed<'a, M>(&self, members: &'a [M]) -> Vec<&'a TypeTag>
    where
        M: WithTypeTag,
    {
        members
            .iter()
            .filter(|member: &&M| !member.is_boxed())
            .map(M::type_tag)
            .collect()
    }

    /// Gets the type tag of each field or each case of the `type_dec` that a value of it has.
    ///
    /// # Note
    /// - Every field of a message is optional, & an enum & a service have no fields.
    /// - A variant has one of its cases, so all of them are here.
    fn required_type_tags<'a>(&self, type_dec: &'a TypeDec) -> Vec<&'a TypeTag> {
        match type_dec {
            TypeDec::Struct(structure) => structure
                .fields()
                .iter()
                .map(WithTypeTag::type_tag)
                .collect(),
            TypeDec::Message(_) | TypeDec::Enum(_) | TypeDec::Service(_) => Vec::default(),
            TypeDec::Variant(variant) => {
                variant.cases().iter().map(WithTypeTag::type_tag).collect()
            }
        }
    }

    /// Gets the indexes of the types that keep each of the `types` from ending.
    ///
    /// # Note
    /// - A type whose values can end has none.
    /// - Every type that never ends holds one that never ends, so such types make a loop.
    fn endless_indexes(&self, types: &[ProjectType<'_>]) -> Vec<Vec<usize>> {
        let required: Vec<Vec<usize>> =
            self.held_indexes(types, Self::required_type_tags, Self::required_name);
        let is_ending: Vec<bool> = self.ending(types, &required);
        required
            .into_iter()
            .enumerate()
            .map(|(index, held): (usize, Vec<usize>)| {
                if is_ending[index] {
                    Vec::default()
                } else {
                    held.into_iter()
                        .filter(|held_index: &usize| !is_ending[*held_index])
                        .collect()
                }
            })
            .collect()
    }

    /// Checks which of the `types` have a value that ends.
    ///
    /// # Note
    /// - The `required` indexes of a type are the types its required fields or its cases hold.
    /// - A type waits for the types it holds.
    /// - When a type ends, the types that wait for it are checked again.
    /// - Each type & each of its held types is visited once.
    fn ending(&self, types: &[ProjectType<'_>], required: &[Vec<usize>]) -> Vec<bool> {
        let mut waiting: Vec<usize> = types
            .iter()
            .zip(required)
            .map(|(project_type, held): (&ProjectType<'_>, &Vec<usize>)| {
                self.waiting_count(project_type.type_dec, held.len())
            })
            .collect();
        let dependents: Vec<Vec<usize>> = self.dependents(required);
        let mut is_ending: Vec<bool> = waiting.iter().map(|count: &usize| *count == 0).collect();
        let mut ended: Vec<usize> = (0..types.len())
            .filter(|index: &usize| is_ending[*index])
            .collect();
        while let Some(index) = ended.pop() {
            for dependent in &dependents[index] {
                if !is_ending[*dependent] {
                    waiting[*dependent] -= 1;
                    if waiting[*dependent] == 0 {
                        is_ending[*dependent] = true;
                        ended.push(*dependent);
                    }
                }
            }
        }
        is_ending
    }

    /// Gets the number of held types that must end before the `type_dec` ends.
    ///
    /// # Note
    /// - A struct ends when every type its `held_count` required fields hold ends.
    /// - A variant ends when one of its cases does.
    /// - A variant waits for one type when each of its cases holds a type of the project.
    /// - A variant without cases ends.
    /// - A message, an enum & a service always end.
    fn waiting_count(&self, type_dec: &TypeDec, held_count: usize) -> usize {
        match type_dec {
            TypeDec::Struct(_) => held_count,
            TypeDec::Message(_) | TypeDec::Enum(_) | TypeDec::Service(_) => 0,
            TypeDec::Variant(variant) => {
                let case_count: usize = variant.cases().len();
                usize::from(case_count > 0 && held_count == case_count)
            }
        }
    }

    /// Gets the indexes of the types that hold each type, from the `held` indexes of each type.
    fn dependents(&self, held: &[Vec<usize>]) -> Vec<Vec<usize>> {
        let mut dependents: Vec<Vec<usize>> = vec![Vec::default(); held.len()];
        for (index, held_indexes) in held.iter().enumerate() {
            for held_index in held_indexes {
                dependents[*held_index].push(index);
            }
        }
        dependents
    }

    /// Finds a loop of the `types`, where the `held` indexes of a type are the types it leads to.
    ///
    /// # Note
    /// - Returns the mod path of the first type of the loop & the name of each type of the loop.
    /// - Each type of the loop holds the next, & the first type is also the last.
    fn find_loop(
        &self,
        types: &[ProjectType<'_>],
        held: &[Vec<usize>],
    ) -> Option<(ModPath, Vec<QualifiedName>)> {
        let indexes: Vec<usize> = self.find_index_loop(held)?;
        let first: &ProjectType<'_> = types.get(*indexes.first()?)?;
        let qualified_names: Vec<QualifiedName> = indexes
            .iter()
            .filter_map(|index: &usize| types.get(*index))
            .map(|project_type: &ProjectType<'_>| project_type.name.clone())
            .collect();
        Some((first.mod_path.clone(), qualified_names))
    }

    /// Gets the indexes of the types each of the `types` holds.
    ///
    /// # Note
    /// - Only the members with the type tags the `followed` fn gets are counted.
    /// - Only the types the `name` fn gets from those type tags are counted.
    fn held_indexes(
        &self,
        types: &[ProjectType<'_>],
        followed: for<'a> fn(&Self, &'a TypeDec) -> Vec<&'a TypeTag>,
        name: for<'a> fn(&Self, &'a TypeTag) -> Option<&'a QualifiedName>,
    ) -> Vec<Vec<usize>> {
        let index_of: BTreeMap<&str, usize> = types
            .iter()
            .enumerate()
            .map(|(index, project_type): (usize, &ProjectType<'_>)| {
                (project_type.name.value(), index)
            })
            .collect();
        types
            .iter()
            .map(|project_type: &ProjectType<'_>| {
                followed(self, project_type.type_dec)
                    .into_iter()
                    .filter_map(|type_tag: &TypeTag| name(self, type_tag))
                    .filter_map(|name: &QualifiedName| index_of.get(name.value()).copied())
                    .collect()
            })
            .collect()
    }

    /// Finds a loop of indexes, where the `held` indexes of an index are the ones it leads to.
    ///
    /// # Note
    /// - Returns the indexes of the loop in order, & the first index is also the last.
    /// - This is a depth-first search, & an index is open while it is on the path of the search.
    /// - An index that leads to an open index closes a loop.
    /// - Each index & each of its held indexes is visited once.
    /// - The search isn't recursive, so a long chain of types can't overflow the stack.
    fn find_index_loop(&self, held: &[Vec<usize>]) -> Option<Vec<usize>> {
        let mut is_seen: Vec<bool> = vec![false; held.len()];
        let mut is_open: Vec<bool> = vec![false; held.len()];
        let mut next: Vec<usize> = vec![0; held.len()];
        let mut path: Vec<usize> = Vec::default();
        for root in 0..held.len() {
            if is_seen[root] {
                continue;
            }
            is_seen[root] = true;
            is_open[root] = true;
            path.push(root);
            while let Some(index) = path.last().copied() {
                match held[index].get(next[index]).copied() {
                    Some(held_index) => {
                        next[index] += 1;
                        if is_open[held_index] {
                            return Some(self.loop_of(&path, held_index));
                        }
                        if !is_seen[held_index] {
                            is_seen[held_index] = true;
                            is_open[held_index] = true;
                            path.push(held_index);
                        }
                    }
                    None => {
                        is_open[index] = false;
                        path.pop();
                    }
                }
            }
        }
        None
    }

    /// Gets the loop of the `path` from the open `start` back to itself.
    fn loop_of(&self, path: &[usize], start: usize) -> Vec<usize> {
        path.iter()
            .copied()
            .skip_while(|index: &usize| *index != start)
            .chain(std::iter::once(start))
            .collect()
    }

    /// Gets the name of the type a value of the `type_tag` holds in its place.
    fn held_name<'a>(&self, type_tag: &'a TypeTag) -> Option<&'a QualifiedName> {
        match type_tag {
            TypeTag::Named(name) => Some(name),
            TypeTag::Array { base, .. } | TypeTag::Option { base } => self.held_name(base),
            TypeTag::General(_)
            | TypeTag::Integer(_)
            | TypeTag::Float(_)
            | TypeTag::Time(_)
            | TypeTag::List { .. }
            | TypeTag::Map { .. } => None,
        }
    }

    /// Gets the name of the type a value of the `type_tag` always has.
    fn required_name<'a>(&self, type_tag: &'a TypeTag) -> Option<&'a QualifiedName> {
        match type_tag {
            TypeTag::Named(name) => Some(name),
            TypeTag::Array { base, .. } => self.required_name(base),
            TypeTag::General(_)
            | TypeTag::Integer(_)
            | TypeTag::Float(_)
            | TypeTag::Time(_)
            | TypeTag::List { .. }
            | TypeTag::Map { .. }
            | TypeTag::Option { .. } => None,
        }
    }
}
