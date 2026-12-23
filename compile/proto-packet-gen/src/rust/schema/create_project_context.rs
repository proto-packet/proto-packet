use crate::rust::{PlainStruct, ProjectContext, RustGenerator};
use crate::{
    ProjectLayout, ProjectLevels, ServiceClients, StructOrder, fixed_point_names, member_types,
};
use proto_packet_tree::{
    LinkedProject, QualifiedName, StructField, TypeDec, TypeTag, WithConfig, WithFieldName,
    WithTypeName, WithTypeTag,
};
use std::collections::{BTreeMap, BTreeSet};

impl RustGenerator {
    //! Project Context

    /// Creates the context of the linked `project`.
    pub(crate) fn project_context(&self, project: &LinkedProject) -> ProjectContext {
        let layout: ProjectLayout = ProjectLayout::new(project);
        let order: StructOrder<'_> = StructOrder::new(project);
        let copy_types: BTreeSet<QualifiedName> = self.copy_types(&order, &layout);
        let dependency_types: BTreeSet<QualifiedName> = self.dependency_types(project);
        let plain_structs: BTreeMap<QualifiedName, PlainStruct> =
            self.plain_structs(&order, &layout, &dependency_types);
        let borrowed_builders: BTreeSet<QualifiedName> =
            self.borrowed_builders(project, &copy_types);
        ProjectContext::new(
            self.type_names(project),
            layout,
            ProjectLevels::new(project),
            copy_types,
            self.types_with_from_field(project),
            plain_structs,
            borrowed_builders,
        )
        .with_dependency_types(dependency_types)
        .with_clients(ServiceClients::new(project))
    }

    /// Gets the name of each type of the `project` whose native type is `Copy`.
    ///
    /// # Note
    /// - A struct is `Copy` only if every field is, and a boxed field isn't.
    /// - An enum is `Copy`, and is never held in a box.
    /// - Each struct is checked once, after the structs it holds, in the struct `order`.
    /// - A message isn't `Copy`, since it keeps the fields it doesn't know.
    fn copy_types(
        &self,
        order: &StructOrder<'_>,
        layout: &ProjectLayout,
    ) -> BTreeSet<QualifiedName> {
        let mut copy_types: BTreeSet<QualifiedName> = layout.enums().clone();
        for (name, structure) in order.structs() {
            let is_copy: bool = structure.fields().iter().all(|field: &StructField| {
                let is_boxed: bool = layout.is_held_boxed(field.is_boxed(), field.type_tag());
                !is_boxed && self.is_type_copy(&copy_types, field.type_tag())
            });
            if is_copy {
                copy_types.insert(name.clone());
            }
        }
        copy_types
    }
}

impl RustGenerator {
    //! Dependency Types

    /// Gets the name of each type of the dependencies of the `project`.
    fn dependency_types(&self, project: &LinkedProject) -> BTreeSet<QualifiedName> {
        project
            .all_type_decs()
            .map(|(name, _): (QualifiedName, &TypeDec)| name)
            .filter(|name: &QualifiedName| project.type_mount(name.to_ref()).is_some())
            .collect()
    }
}

impl RustGenerator {
    //! Renamed Types

    /// Gets the name in Rust of each type of the `project` with a `rust.name` config.
    fn type_names(&self, project: &LinkedProject) -> BTreeMap<QualifiedName, String> {
        let mut type_names: BTreeMap<QualifiedName, String> = BTreeMap::default();
        for (name, type_dec) in project.all_type_decs() {
            let rust_name: &str = Self::LANGUAGE.type_name(type_dec);
            if rust_name != type_dec.type_name().value() {
                type_names.insert(name, rust_name.to_string());
            }
        }
        type_names
    }
}

impl RustGenerator {
    //! Borrowed Builders

    /// Gets the name of each type of the `project` whose builder borrows data.
    ///
    /// # Note
    /// - A builder borrows when a field or a case of its type borrows.
    /// - Text, a collection, an optional value and a boxed builder borrow.
    /// - A field or a case of a type whose own builder borrows also borrows.
    fn borrowed_builders(
        &self,
        project: &LinkedProject,
        copy_types: &BTreeSet<QualifiedName>,
    ) -> BTreeSet<QualifiedName> {
        fixed_point_names(
            project,
            |borrowed: &BTreeSet<QualifiedName>, type_dec: &TypeDec| {
                self.is_builder_borrowing(copy_types, borrowed, type_dec)
            },
        )
    }

    /// Checks if the builder of the `type_dec` borrows, when the builders of the `borrowed` do.
    fn is_builder_borrowing(
        &self,
        copy_types: &BTreeSet<QualifiedName>,
        borrowed: &BTreeSet<QualifiedName>,
        type_dec: &TypeDec,
    ) -> bool {
        self.builder_members(type_dec)
            .into_iter()
            .any(|(type_tag, is_boxed): (&TypeTag, bool)| {
                self.is_builder_member_borrowed(copy_types, borrowed, type_tag, is_boxed)
            })
    }

    /// Gets the builder type tag of each field or case of the `type_dec`, and if it is boxed.
    ///
    /// # Note
    /// - An optional field of a struct is the builder type of its base type, in an `Option`.
    fn builder_members<'a>(&self, type_dec: &'a TypeDec) -> Vec<(&'a TypeTag, bool)> {
        let is_struct: bool = matches!(type_dec, TypeDec::Struct(_));
        member_types(type_dec)
            .into_iter()
            .map(|(type_tag, is_boxed): (&'a TypeTag, bool)| match type_tag {
                TypeTag::Option { base } if is_struct => (&**base, is_boxed),
                _ => (type_tag, is_boxed),
            })
            .collect()
    }
}

impl RustGenerator {
    //! From Fields

    /// Gets the name of each struct and each message of the `project` with a field named `from`.
    ///
    /// # Note
    /// - A case of a variant has an uppercase name, so it is never named `from`.
    fn types_with_from_field(&self, project: &LinkedProject) -> BTreeSet<QualifiedName> {
        project
            .all_type_decs()
            .filter(|(_, type_dec): &(QualifiedName, &TypeDec)| self.is_from_type_dec(type_dec))
            .map(|(name, _): (QualifiedName, &TypeDec)| name)
            .collect()
    }

    /// Checks if the `type_dec` is a struct or a message with a field named `from` in Rust.
    fn is_from_type_dec(&self, type_dec: &TypeDec) -> bool {
        match type_dec {
            TypeDec::Struct(structure) => self.is_any_named_from(structure.fields()),
            TypeDec::Message(message) => self.is_any_named_from(message.fields()),
            TypeDec::Enum(_) | TypeDec::Variant(_) | TypeDec::Service(_) => false,
        }
    }

    /// Checks if one of the `fields` is named `from` in Rust.
    fn is_any_named_from<F>(&self, fields: &[F]) -> bool
    where
        F: WithConfig + WithFieldName,
    {
        fields
            .iter()
            .any(|field: &F| Self::LANGUAGE.field_name(field) == Self::FROM)
    }
}
