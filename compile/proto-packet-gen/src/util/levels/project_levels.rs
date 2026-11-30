use crate::TypeLevels;
use proto_packet_tree::{
    LinkedProject, MessageField, QualifiedName, QualifiedNameRef, StructField, TypeDec, TypeTag,
    VariantCase, WithTypeName, WithTypeTag,
};
use std::collections::BTreeMap;

/// The levels of the types of a linked project.
///
/// # Note
/// - A struct, a message or a variant is a level, & a value in it is a level below it.
/// - A list, an array or a map isn't a level, & neither is an enum.
/// - A type in a loop holds itself, so its values have no most levels.
/// - A type that holds a type with no most levels has none either.
#[must_use]
#[derive(Clone, Eq, PartialEq, Debug)]
pub struct ProjectLevels {
    levels: BTreeMap<QualifiedName, TypeLevels>,
}

impl ProjectLevels {
    //! Constants

    /// The most levels a value nests, counting itself.
    ///
    /// # Note
    /// - This is a limit of the format, so the runtime of each language has it too.
    pub const MAX_NESTED_LEVELS: usize = 64;

    /// The levels of a type whose values have no most levels.
    const NO_MOST: TypeLevels = TypeLevels::new(None, 0);

    /// The levels of a value that isn't a struct, a message or a variant & can't hold one.
    const NO_LEVELS: TypeLevels = TypeLevels::new(Some(0), 0);
}

impl ProjectLevels {
    //! Construction

    /// Creates the levels of the types of the linked `project`.
    pub fn new(project: &LinkedProject) -> Self {
        let mut type_decs: Vec<(QualifiedName, &TypeDec)> = Vec::default();
        for (mod_path, schema_file) in project.schema_files() {
            for type_dec in schema_file.type_decs() {
                let name: QualifiedName =
                    QualifiedName::from_parts(mod_path.to_ref(), type_dec.type_name());
                type_decs.push((name, type_dec));
            }
        }
        let held: Vec<Vec<usize>> = Self::held_indexes(type_decs.as_slice());
        let mut levels: Vec<TypeLevels> = Self::ranges(type_decs.as_slice(), held.as_slice());
        Self::count(held.as_slice(), levels.as_mut_slice());
        Self {
            levels: type_decs
                .into_iter()
                .map(|(name, _): (QualifiedName, &TypeDec)| name)
                .zip(levels)
                .collect(),
        }
    }

    /// Gets the indexes of the types each of the `type_decs` holds.
    fn held_indexes(type_decs: &[(QualifiedName, &TypeDec)]) -> Vec<Vec<usize>> {
        let index_of: BTreeMap<&str, usize> = Self::index_of(type_decs);
        type_decs
            .iter()
            .map(|(_, type_dec): &(QualifiedName, &TypeDec)| {
                let mut names: Vec<&QualifiedName> = Vec::default();
                for type_tag in Self::type_tags(type_dec) {
                    Self::add_names(type_tag, &mut names);
                }
                names
                    .into_iter()
                    .filter_map(|name: &QualifiedName| index_of.get(name.value()).copied())
                    .collect()
            })
            .collect()
    }

    /// Gets the index of each of the `type_decs` by its name.
    fn index_of<'a>(type_decs: &'a [(QualifiedName, &TypeDec)]) -> BTreeMap<&'a str, usize> {
        type_decs
            .iter()
            .enumerate()
            .map(|(index, (name, _)): (usize, &(QualifiedName, &TypeDec))| (name.value(), index))
            .collect()
    }

    /// Gets the type tag of each field or each case of the `type_dec`.
    ///
    /// # Note
    /// - A service holds no values, so it has none.
    fn type_tags(type_dec: &TypeDec) -> Vec<&TypeTag> {
        match type_dec {
            TypeDec::Struct(structure) => structure
                .fields()
                .iter()
                .map(StructField::type_tag)
                .collect(),
            TypeDec::Message(message) => message
                .fields()
                .iter()
                .map(MessageField::type_tag)
                .collect(),
            TypeDec::Enum(_) | TypeDec::Service(_) => Vec::default(),
            TypeDec::Variant(variant) => {
                variant.cases().iter().map(VariantCase::type_tag).collect()
            }
        }
    }

    /// Adds the name of each type a value of the `type_tag` can hold to the `names`.
    fn add_names<'a>(type_tag: &'a TypeTag, names: &mut Vec<&'a QualifiedName>) {
        match type_tag {
            TypeTag::General(_) | TypeTag::Integer(_) | TypeTag::Float(_) | TypeTag::Time(_) => {}
            TypeTag::Named(name) => names.push(name),
            TypeTag::List { base } | TypeTag::Array { base, .. } | TypeTag::Option { base } => {
                Self::add_names(base, names)
            }
            TypeTag::Map { key, value } => {
                Self::add_names(key, names);
                Self::add_names(value, names);
            }
        }
    }

    /// Gets the least & the most levels of each of the `type_decs`.
    ///
    /// # Note
    /// - The `held` indexes of a type are the types it holds.
    /// - This is a depth-first search, where a type gets its levels after the types it holds.
    /// - A type that holds a type the search is still in is in a loop with it.
    /// - The search isn't recursive, so a long chain of types can't overflow the stack.
    fn ranges(type_decs: &[(QualifiedName, &TypeDec)], held: &[Vec<usize>]) -> Vec<TypeLevels> {
        let index_of: BTreeMap<&str, usize> = Self::index_of(type_decs);
        let mut levels: Vec<Option<TypeLevels>> = vec![None; type_decs.len()];
        let mut is_seen: Vec<bool> = vec![false; type_decs.len()];
        let mut next: Vec<usize> = vec![0; type_decs.len()];
        let mut path: Vec<usize> = Vec::default();
        for root in 0..type_decs.len() {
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
                        let named = |name: &QualifiedName| -> TypeLevels {
                            index_of
                                .get(name.value())
                                .and_then(|held_index: &usize| levels[*held_index])
                                .unwrap_or(Self::NO_MOST)
                        };
                        let type_levels: TypeLevels =
                            Self::type_dec_levels(type_decs[index].1, &named);
                        levels[index] = Some(type_levels);
                        path.pop();
                    }
                }
            }
        }
        levels
            .into_iter()
            .map(|levels: Option<TypeLevels>| levels.unwrap_or(Self::NO_MOST))
            .collect()
    }

    /// Gets the least & the most levels of the `type_dec`.
    ///
    /// # Note
    /// - The `named` fn gets the levels of a type by its name.
    /// - A struct has the levels of the fields it always has, & an optional field can be absent.
    /// - A message can have no fields, & a variant can hold an unrecognized case.
    /// - A value of a message or a variant can be one level.
    fn type_dec_levels<F>(type_dec: &TypeDec, named: &F) -> TypeLevels
    where
        F: Fn(&QualifiedName) -> TypeLevels,
    {
        let mut most: Option<usize> = Some(0);
        let mut least: usize = 0;
        let mut add = |type_tag: &TypeTag, is_required: bool| {
            let levels: TypeLevels = Self::type_tag_levels(type_tag, named);
            most = most
                .zip(levels.most())
                .map(|(a, b): (usize, usize)| a.max(b));
            if is_required {
                least = least.max(levels.least());
            }
        };
        match type_dec {
            TypeDec::Struct(structure) => {
                for field in structure.fields() {
                    add(field.type_tag(), true);
                }
            }
            TypeDec::Message(message) => {
                for field in message.fields() {
                    add(field.type_tag(), false);
                }
            }
            TypeDec::Enum(_) | TypeDec::Service(_) => return Self::NO_LEVELS,
            TypeDec::Variant(variant) => {
                for case in variant.cases() {
                    add(case.type_tag(), false);
                }
            }
        }
        TypeLevels::new(most.map(|most: usize| most + 1), least + 1)
    }

    /// Gets the levels of a value of the `type_tag`.
    ///
    /// # Note
    /// - The `named` fn gets the levels of a type by its name.
    /// - An array always has elements.
    /// - A list or a map can be empty & an option can be absent, so it can have no levels.
    /// - A list, an array or a map counts its levels when one of its elements does.
    fn type_tag_levels<F>(type_tag: &TypeTag, named: &F) -> TypeLevels
    where
        F: Fn(&QualifiedName) -> TypeLevels,
    {
        match type_tag {
            TypeTag::General(_) | TypeTag::Integer(_) | TypeTag::Float(_) | TypeTag::Time(_) => {
                Self::NO_LEVELS
            }
            TypeTag::Named(name) => named(name),
            TypeTag::Array { base, .. } => Self::type_tag_levels(base, named),
            TypeTag::List { base } | TypeTag::Option { base } => {
                let base: TypeLevels = Self::type_tag_levels(base, named);
                TypeLevels::new(base.most(), 0).with_counted(base.is_counted())
            }
            TypeTag::Map { key, value } => {
                let key: TypeLevels = Self::type_tag_levels(key, named);
                let value: TypeLevels = Self::type_tag_levels(value, named);
                let most: Option<usize> = key
                    .most()
                    .zip(value.most())
                    .map(|(a, b): (usize, usize)| a.max(b));
                TypeLevels::new(most, 0).with_counted(key.is_counted() || value.is_counted())
            }
        }
    }

    /// Sets which of the types with the `levels` count them.
    ///
    /// # Note
    /// - The `held` indexes of a type are the types it holds.
    /// - A type with no most levels, or with more than a value nests, counts them.
    /// - A value held by a type that counts can be left with any number of levels.
    /// - So its type counts them too, unless every value of it has the same levels.
    fn count(held: &[Vec<usize>], levels: &mut [TypeLevels]) {
        let mut counted: Vec<usize> = Vec::default();
        for (index, type_levels) in levels.iter_mut().enumerate() {
            if type_levels
                .most()
                .is_none_or(|most: usize| most > Self::MAX_NESTED_LEVELS)
            {
                *type_levels = type_levels.with_counted(true);
                counted.push(index);
            }
        }
        while let Some(index) = counted.pop() {
            for held_index in &held[index] {
                let held_levels: TypeLevels = levels[*held_index];
                if !held_levels.is_counted() && !held_levels.is_exact() {
                    levels[*held_index] = held_levels.with_counted(true);
                    counted.push(*held_index);
                }
            }
        }
    }
}

impl ProjectLevels {
    //! Properties

    /// Gets the levels of the type with the `name`.
    pub fn named_levels(&self, name: QualifiedNameRef<'_>) -> TypeLevels {
        let levels: Option<&TypeLevels> = self.levels.get(name.value());
        debug_assert!(levels.is_some(), "the project must be linked");

        levels.copied().unwrap_or(Self::NO_MOST.with_counted(true))
    }

    /// Gets the levels of a value of the `type_tag`.
    pub fn type_levels(&self, type_tag: &TypeTag) -> TypeLevels {
        Self::type_tag_levels(type_tag, &|name: &QualifiedName| {
            self.named_levels(name.to_ref())
        })
    }
}
