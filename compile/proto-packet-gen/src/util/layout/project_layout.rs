use crate::{StructLayout, StructOrder};
use proto_packet_tree::{
    LinkedProject, QualifiedName, QualifiedNameRef, TypeDec, TypeTag, WithTypeName,
};
use std::collections::{BTreeMap, BTreeSet};

/// The layout of a linked project, which is the size of each of its types.
///
/// # Note
/// - Each struct is laid out once, so the layout of a struct never lays out another struct.
/// - A message & a variant are always variable-size.
/// - An enum is the `u16` of its tag number.
#[must_use]
#[derive(Clone, Eq, PartialEq, Debug)]
pub struct ProjectLayout {
    sizes: BTreeMap<QualifiedName, Option<usize>>,
    enums: BTreeSet<QualifiedName>,
    variants: BTreeSet<QualifiedName>,
}

impl ProjectLayout {
    //! Constants

    /// The size of an enum.
    pub const ENUM_SIZE: usize = 2;
}

impl ProjectLayout {
    //! Construction

    /// Creates the layout of the linked `project`.
    ///
    /// # Note
    /// - An enum has its size, & a message or a variant has none, before any struct is laid out.
    /// - A struct is laid out after the structs it holds, so their sizes are known.
    /// - A struct in a loop holds a struct that isn't laid out yet, which is variable-size.
    /// - A struct that holds itself is variable-size.
    pub fn new(project: &LinkedProject) -> Self {
        let mut layout: Self = Self {
            sizes: BTreeMap::default(),
            enums: BTreeSet::default(),
            variants: BTreeSet::default(),
        };
        for (mod_path, schema_file) in project.schema_files() {
            for type_dec in schema_file.type_decs() {
                let name: QualifiedName =
                    QualifiedName::from_parts(mod_path.to_ref(), type_dec.type_name());
                layout.add_type_dec(name, type_dec);
            }
        }
        layout.add_struct_sizes(project);
        layout
    }

    /// Adds the `type_dec` with the `name`, with the size of an enum.
    ///
    /// # Note
    /// - A service holds no values, so it has no size.
    fn add_type_dec(&mut self, name: QualifiedName, type_dec: &TypeDec) {
        match type_dec {
            TypeDec::Struct(_) | TypeDec::Message(_) => {
                self.sizes.insert(name, None);
            }
            TypeDec::Variant(_) => {
                self.sizes.insert(name.clone(), None);
                self.variants.insert(name);
            }
            TypeDec::Enum(_) => {
                self.sizes.insert(name.clone(), Some(Self::ENUM_SIZE));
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
                self.sizes.insert(name.clone(), Some(struct_layout.size()));
            }
        }
    }
}

impl ProjectLayout {
    //! Sizes

    /// Gets the size of the type with the `name`, which a variable-size type doesn't have.
    pub fn fixed_size(&self, name: QualifiedNameRef<'_>) -> Option<usize> {
        let size: Option<&Option<usize>> = self.sizes.get(name.value());
        debug_assert!(size.is_some(), "the project must be linked");

        size.copied().flatten()
    }
}

impl ProjectLayout {
    //! Kinds

    /// Gets the names of the enums of the project.
    #[must_use]
    pub fn enums(&self) -> &BTreeSet<QualifiedName> {
        &self.enums
    }

    /// Checks if the `type_tag` is an enum of the project.
    #[must_use]
    pub fn is_enum(&self, type_tag: &TypeTag) -> bool {
        matches!(type_tag, TypeTag::Named(name) if self.enums.contains(name.value()))
    }

    /// Checks if the `type_tag` is a variant of the project.
    #[must_use]
    pub fn is_variant(&self, type_tag: &TypeTag) -> bool {
        matches!(type_tag, TypeTag::Named(name) if self.variants.contains(name.value()))
    }
}
