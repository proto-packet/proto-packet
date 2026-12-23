use crate::{StructLayout, StructOrder, TypeLayout};
use proto_packet_tree::{LinkedProject, QualifiedName, QualifiedNameRef, TypeDec, TypeTag};
use std::collections::{BTreeMap, BTreeSet};

/// The size of each type of a linked project.
///
/// # Note
/// - A struct is laid out from the sizes of the structs it holds.
/// - A message and a variant are always variable-size.
/// - An enum is the `u16` of its tag number.
/// - The types of the dependencies have their sizes too.
#[must_use]
#[derive(Clone, Eq, PartialEq, Debug)]
pub struct ProjectLayout {
    sizes: BTreeMap<QualifiedName, Option<u64>>,
    enums: BTreeSet<QualifiedName>,
    messages: BTreeSet<QualifiedName>,
    variants: BTreeSet<QualifiedName>,
}

impl ProjectLayout {
    //! Construction

    /// Creates the layout of the linked `project`.
    ///
    /// # Note
    /// - An enum has its size, and a message or a variant has none, before any struct is laid out.
    /// - A struct is laid out after the structs it holds, so their sizes are known.
    /// - Every struct of a loop is variable-size, since one holds a struct not laid out yet.
    pub fn new(project: &LinkedProject) -> Self {
        let mut layout: Self = Self {
            sizes: BTreeMap::default(),
            enums: BTreeSet::default(),
            messages: BTreeSet::default(),
            variants: BTreeSet::default(),
        };
        for (name, type_dec) in project.all_type_decs() {
            layout.add_type_dec(name, type_dec);
        }
        layout.add_struct_sizes(project);
        layout
    }

    /// Adds the `type_dec` with the `name`.
    ///
    /// # Note
    /// - Only an enum gets its size here, since a struct is laid out later.
    /// - A service holds no values, so it has no size.
    fn add_type_dec(&mut self, name: QualifiedName, type_dec: &TypeDec) {
        match type_dec {
            TypeDec::Struct(_) => {
                self.sizes.insert(name, None);
            }
            TypeDec::Message(_) => {
                self.sizes.insert(name.clone(), None);
                self.messages.insert(name);
            }
            TypeDec::Variant(_) => {
                self.sizes.insert(name.clone(), None);
                self.variants.insert(name);
            }
            TypeDec::Enum(_) => {
                self.sizes
                    .insert(name.clone(), Some(TypeLayout::ENUM_SIZE as u64));
                self.enums.insert(name);
            }
            TypeDec::Service(_) => {}
        }
    }

    /// Adds the size of each fixed-size struct of the linked `project`.
    fn add_struct_sizes(&mut self, project: &LinkedProject) {
        let order: StructOrder<'_> = StructOrder::new(project);
        for (name, structure) in order.structs() {
            let struct_layout: StructLayout = StructLayout::new(self, structure);
            if struct_layout.is_fixed_size() {
                self.sizes
                    .insert(name.clone(), Some(struct_layout.size_u64()));
            }
        }
    }
}

impl ProjectLayout {
    //! Sizes

    /// Gets the fixed size of the type with the `name`.
    #[must_use]
    pub fn fixed_size(&self, name: QualifiedNameRef<'_>) -> Option<usize> {
        self.fixed_size_u64(name)
            .map(|size: u64| usize::try_from(size).unwrap_or(usize::MAX))
    }

    /// Gets the fixed size of the type with the `name` in `u64` bytes.
    #[must_use]
    pub fn fixed_size_u64(&self, name: QualifiedNameRef<'_>) -> Option<u64> {
        let size: Option<&Option<u64>> = self.sizes.get(name.value());
        debug_assert!(size.is_some(), "the project must be linked");

        size.copied().flatten()
    }
}

impl ProjectLayout {
    //! Kinds

    /// Gets the names of the enums of the project.
    pub fn enums(&self) -> &BTreeSet<QualifiedName> {
        &self.enums
    }

    /// Checks if the `type_tag` is an enum of the project.
    #[must_use]
    pub fn is_enum(&self, type_tag: &TypeTag) -> bool {
        matches!(type_tag, TypeTag::Named(name) if self.enums.contains(name.value()))
    }

    /// Checks if a field or a case of the `type_tag` is in a `Box`, when the schema `is_boxed`.
    ///
    /// # Note
    /// - An enum is never held in a `Box`, since it is small and can't hold itself.
    /// - An optional value is boxed as its base type.
    #[must_use]
    pub fn is_held_boxed(&self, is_boxed: bool, type_tag: &TypeTag) -> bool {
        let base: &TypeTag = match type_tag {
            TypeTag::Option { base } => base,
            _ => type_tag,
        };
        is_boxed && !self.is_enum(base)
    }

    /// Checks if no value of the `type_tag` is zeros or no bytes, since it is an enum or a variant.
    #[must_use]
    pub fn is_never_zero(&self, type_tag: &TypeTag) -> bool {
        self.is_enum(type_tag) || self.is_variant(type_tag)
    }

    /// Checks if the values of the `type_tag` are ordered by their encoded bytes.
    ///
    /// # Note
    /// - Only the values of a message and a variant are.
    #[must_use]
    pub(crate) fn is_ordered_by_bytes(&self, type_tag: &TypeTag) -> bool {
        self.is_message(type_tag) || self.is_variant(type_tag)
    }

    /// Checks if the `type_tag` is a message of the project.
    fn is_message(&self, type_tag: &TypeTag) -> bool {
        matches!(type_tag, TypeTag::Named(name) if self.messages.contains(name.value()))
    }

    /// Checks if the `type_tag` is a variant of the project.
    #[must_use]
    pub fn is_variant(&self, type_tag: &TypeTag) -> bool {
        matches!(type_tag, TypeTag::Named(name) if self.variants.contains(name.value()))
    }
}
