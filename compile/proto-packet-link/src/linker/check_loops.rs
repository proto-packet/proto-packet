use crate::{LinkError, ProjectLinker};
use proto_packet_tree::{
    ModPath, Project, QualifiedName, SubService, TypeDec, TypeTag, VariantCase, WithTypeTag,
};
use std::collections::BTreeMap;

/// A type declaration of a project, with its name.
struct ProjectType<'a> {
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
    //! - A list, a set or a map can be empty, so it isn't part of a loop.
    //! - An option has the place of its base type even when it is absent, so it holds its base.
    //! - A type of a dependency can't hold a type of the project, so it isn't part of a loop.
    //! - A loop of services has no end, since each one has the next as a sub-service.

    /// Checks the loops of services and of types in the linked `project`.
    pub(crate) fn check_loops(&self, project: &Project) -> Result<(), LinkError> {
        let types: Vec<ProjectType<'_>> = self.project_types(project);
        self.check_service_loop(&types)?;
        self.check_type_loop(&types)?;
        self.check_required_loop(&types)
    }

    /// Checks that no service of the `types` is a sub-service of itself.
    fn check_service_loop(&self, types: &[ProjectType<'_>]) -> Result<(), LinkError> {
        let sub_services: Vec<Vec<usize>> = self.indexes(types, |type_dec: &TypeDec| {
            let TypeDec::Service(service) = type_dec else {
                return Vec::default();
            };
            service
                .sub_services()
                .iter()
                .map(SubService::service_name)
                .collect()
        });
        let is_ending: Vec<bool> = self.passing(types, &sub_services, Self::is_every_held);
        match self.find_loop(types, &sub_services, &is_ending) {
            Some((mod_path, qualified_names)) => Err(LinkError::ServiceLoop {
                mod_path,
                qualified_names,
            }),
            None => Ok(()),
        }
    }

    /// Checks that no type of the `types` holds itself without a `box`.
    fn check_type_loop(&self, types: &[ProjectType<'_>]) -> Result<(), LinkError> {
        let unboxed: Vec<Vec<usize>> =
            self.held_indexes(types, Self::unboxed_type_tags, Self::held_name);
        let is_sized: Vec<bool> = self.passing(types, &unboxed, Self::is_every_held);
        match self.find_loop(types, &unboxed, &is_sized) {
            Some((mod_path, qualified_names)) => Err(LinkError::TypeLoop {
                mod_path,
                qualified_names,
            }),
            None => Ok(()),
        }
    }

    /// Checks that each type of the `types` has a value that ends.
    fn check_required_loop(&self, types: &[ProjectType<'_>]) -> Result<(), LinkError> {
        let required: Vec<Vec<usize>> =
            self.held_indexes(types, Self::required_type_tags, Self::required_name);
        let is_ending: Vec<bool> = self.passing(types, &required, Self::is_ending);
        match self.find_loop(types, &required, &is_ending) {
            Some((mod_path, qualified_names)) => Err(LinkError::RequiredLoop {
                mod_path,
                qualified_names,
            }),
            None => Ok(()),
        }
    }

    /// Gets each type declaration of the `project`.
    fn project_types<'a>(&self, project: &'a Project) -> Vec<ProjectType<'a>> {
        project
            .type_decs()
            .map(|(name, type_dec): (QualifiedName, &TypeDec)| ProjectType { name, type_dec })
            .collect()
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
            TypeDec::Variant(variant) => variant
                .cases()
                .iter()
                .filter(|case: &&VariantCase| !case.is_boxed())
                .filter_map(VariantCase::type_tag)
                .collect(),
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
    /// - Every field of a message is optional, and an enum and a service have no fields.
    /// - A variant has one of its cases, so all of them are here.
    /// - A case without a value holds no type.
    fn required_type_tags<'a>(&self, type_dec: &'a TypeDec) -> Vec<&'a TypeTag> {
        match type_dec {
            TypeDec::Struct(structure) => structure
                .fields()
                .iter()
                .map(WithTypeTag::type_tag)
                .collect(),
            TypeDec::Message(_) | TypeDec::Enum(_) | TypeDec::Service(_) => Vec::default(),
            TypeDec::Variant(variant) => variant
                .cases()
                .iter()
                .filter_map(VariantCase::type_tag)
                .collect(),
        }
    }

    /// Checks which of the `types` pass the `check`, from the `held` indexes of each type.
    ///
    /// # Note
    /// - A type is checked again until no more types pass.
    fn passing(
        &self,
        types: &[ProjectType<'_>],
        held: &[Vec<usize>],
        check: fn(&Self, &TypeDec, &[usize], &[bool]) -> bool,
    ) -> Vec<bool> {
        let mut is_passing: Vec<bool> = vec![false; types.len()];
        let mut is_changed: bool = true;
        while is_changed {
            is_changed = false;
            for (index, project_type) in types.iter().enumerate() {
                if !is_passing[index]
                    && check(self, project_type.type_dec, &held[index], &is_passing)
                {
                    is_passing[index] = true;
                    is_changed = true;
                }
            }
        }
        is_passing
    }

    /// Checks if each of the `held` types `is_passing`.
    ///
    /// # Note
    /// - A value of a type has a size when each type it holds in its place has one.
    /// - A service is in no loop when none of its sub-services is.
    fn is_every_held(&self, _type_dec: &TypeDec, held: &[usize], is_passing: &[bool]) -> bool {
        held.iter().all(|index: &usize| is_passing[*index])
    }

    /// Checks if a value of the `type_dec` can end, when the `held` types that are `is_ending` can.
    ///
    /// # Note
    /// - A struct ends when every type its required fields hold ends.
    /// - A variant ends when one of its cases does, or when a case holds no type of the project.
    /// - A message, an enum and a service always end.
    fn is_ending(&self, type_dec: &TypeDec, held: &[usize], is_ending: &[bool]) -> bool {
        match type_dec {
            TypeDec::Struct(_) => held.iter().all(|index: &usize| is_ending[*index]),
            TypeDec::Message(_) | TypeDec::Enum(_) | TypeDec::Service(_) => true,
            TypeDec::Variant(variant) => {
                let is_waiting: bool = !held.is_empty() && held.len() == variant.cases().len();
                !is_waiting || held.iter().any(|index: &usize| is_ending[*index])
            }
        }
    }

    /// Finds a loop of the `types` that aren't `is_passing`, where a type holds its `held` types.
    ///
    /// # Note
    /// - Returns the mod path of the first type of the loop and the name of each type of the loop.
    /// - Each type of the loop holds the next, and the first type is also the last.
    fn find_loop(
        &self,
        types: &[ProjectType<'_>],
        held: &[Vec<usize>],
        is_passing: &[bool],
    ) -> Option<(ModPath, Vec<QualifiedName>)> {
        let indexes: Vec<usize> = self.walk_loop(held, is_passing)?;
        let first: &ProjectType<'_> = types.get(*indexes.first()?)?;
        let qualified_names: Vec<QualifiedName> = indexes
            .iter()
            .filter_map(|index: &usize| types.get(*index))
            .map(|project_type: &ProjectType<'_>| project_type.name.clone())
            .collect();
        let mod_path: ModPath = first.name.to_ref().mod_path()?.into_owned();
        Some((mod_path, qualified_names))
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
        self.indexes(types, |type_dec: &TypeDec| {
            followed(self, type_dec)
                .into_iter()
                .filter_map(|type_tag: &TypeTag| name(self, type_tag))
                .collect()
        })
    }

    /// Gets the indexes of the types with the names the `names` fn gets from each of the `types`.
    fn indexes(
        &self,
        types: &[ProjectType<'_>],
        names: impl for<'a> Fn(&'a TypeDec) -> Vec<&'a QualifiedName>,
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
                names(project_type.type_dec)
                    .into_iter()
                    .filter_map(|name: &QualifiedName| index_of.get(name.value()).copied())
                    .collect()
            })
            .collect()
    }

    /// Walks from the first index that isn't `is_passing` to a loop of such indexes.
    ///
    /// # Note
    /// - Returns the indexes of the loop in order, and the first index is also the last.
    /// - Each index that isn't passing holds one that isn't, so the walk always reaches a loop.
    fn walk_loop(&self, held: &[Vec<usize>], is_passing: &[bool]) -> Option<Vec<usize>> {
        let mut path: Vec<usize> = vec![is_passing.iter().position(|passing: &bool| !*passing)?];
        while let Some(next) = self.next_failing(held, is_passing, *path.last()?) {
            if let Some(start) = path.iter().position(|index: &usize| *index == next) {
                path.drain(..start);
                path.push(next);
                return Some(path);
            }
            path.push(next);
        }
        None
    }

    /// Gets the first index the `index` holds that isn't `is_passing`.
    fn next_failing(
        &self,
        held: &[Vec<usize>],
        is_passing: &[bool],
        index: usize,
    ) -> Option<usize> {
        held[index]
            .iter()
            .copied()
            .find(|held_index: &usize| !is_passing[*held_index])
    }

    /// Gets the name of the type a value of the `type_tag` holds in its place.
    fn held_name<'a>(&self, type_tag: &'a TypeTag) -> Option<&'a QualifiedName> {
        match type_tag {
            TypeTag::Named(name) => Some(name),
            TypeTag::Array { base, .. } | TypeTag::Option { base } => self.held_name(base),
            TypeTag::General(_)
            | TypeTag::Integer(_)
            | TypeTag::Float(_)
            | TypeTag::Fixed(_)
            | TypeTag::Probability(_)
            | TypeTag::Time(_)
            | TypeTag::List { .. }
            | TypeTag::Set { .. }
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
            | TypeTag::Fixed(_)
            | TypeTag::Probability(_)
            | TypeTag::Time(_)
            | TypeTag::List { .. }
            | TypeTag::Set { .. }
            | TypeTag::Map { .. }
            | TypeTag::Option { .. } => None,
        }
    }
}
