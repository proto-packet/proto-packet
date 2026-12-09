use crate::cpp::{CppGenerator, ProjectContext};
use crate::{ProjectLayout, fixed_point_names};
use proto_packet_tree::{
    GeneralType, LinkedProject, QualifiedName, StructField, TypeDec, TypeTag, Variant, VariantCase,
    WithTypeName, WithTypeTag,
};
use std::collections::{BTreeMap, BTreeSet};

impl CppGenerator {
    //! Project Context

    /// Creates the context of the linked `project`.
    pub(crate) fn project_context(&self, project: &LinkedProject) -> ProjectContext {
        let layout: ProjectLayout = ProjectLayout::new(project);
        let self_built: BTreeSet<QualifiedName> = self.self_built_types(project, &layout);
        ProjectContext::new(
            layout,
            self.type_names(project),
            self.default_cases(project),
            self.first_cases(project),
            self_built,
        )
    }

    /// Gets the C++ name of each type of the `project` with a `cpp.name` config.
    fn type_names(&self, project: &LinkedProject) -> BTreeMap<QualifiedName, String> {
        let mut type_names: BTreeMap<QualifiedName, String> = BTreeMap::default();
        for (name, type_dec) in project.type_decs() {
            let cpp_name: &str = Self::LANGUAGE.type_name(type_dec);
            if cpp_name != name.type_name().value() {
                type_names.insert(name, cpp_name.to_string());
            }
        }
        type_names
    }
}

impl CppGenerator {
    //! Self-Built Types

    /// Gets the name of each type of the `project` that is its own builder, with the `layout`.
    ///
    /// # Note
    /// - A plain struct holds only numbers, enums & self-built types, in arrays & options too.
    /// - A plain struct holds nothing in a box, so it is cheap to copy.
    /// - A variant without cases can only be a case it doesn't know.
    fn self_built_types(
        &self,
        project: &LinkedProject,
        layout: &ProjectLayout,
    ) -> BTreeSet<QualifiedName> {
        fixed_point_names(
            project,
            |built: &BTreeSet<QualifiedName>, type_dec: &TypeDec| match type_dec {
                TypeDec::Struct(structure) => {
                    structure.fields().iter().all(|field: &StructField| {
                        !layout.is_held_boxed(field.is_boxed(), field.type_tag())
                            && self.is_self_built_value(built, layout, field.type_tag())
                    })
                }
                TypeDec::Variant(variant) => variant.cases().is_empty(),
                TypeDec::Message(_) | TypeDec::Enum(_) | TypeDec::Service(_) => false,
            },
        )
    }

    /// Checks if a value of the `type_tag` is its own builder, when the `built` types are.
    fn is_self_built_value(
        &self,
        built: &BTreeSet<QualifiedName>,
        layout: &ProjectLayout,
        type_tag: &TypeTag,
    ) -> bool {
        match type_tag {
            TypeTag::General(general) => {
                !matches!(general, GeneralType::String | GeneralType::Bitset)
            }
            TypeTag::Integer(_) | TypeTag::Float(_) | TypeTag::Time(_) => true,
            TypeTag::Named(name) => layout.is_enum(type_tag) || built.contains(name.value()),
            TypeTag::Array { base, .. } | TypeTag::Option { base } => {
                self.is_self_built_value(built, layout, base)
            }
            TypeTag::List { .. } | TypeTag::Set { .. } | TypeTag::Map { .. } => false,
        }
    }
}

impl CppGenerator {
    //! First Cases

    /// Gets the C++ name of the first case of each enum of the `project` with a case.
    fn first_cases(&self, project: &LinkedProject) -> BTreeMap<QualifiedName, String> {
        project
            .type_decs()
            .filter_map(
                |(name, type_dec): (QualifiedName, &TypeDec)| match type_dec {
                    TypeDec::Enum(enumeration) => {
                        Some((name, self.case_ident(enumeration.cases().first()?)))
                    }
                    _ => None,
                },
            )
            .collect()
    }
}

impl CppGenerator {
    //! Default Cases

    /// Gets the index of the case a default value of each variant of the `project` has.
    ///
    /// # Note
    /// - It is the first case whose value has a default value, since a box holds a value.
    /// - A variant without such a case has no default case.
    fn default_cases(&self, project: &LinkedProject) -> BTreeMap<QualifiedName, usize> {
        let defaults: BTreeSet<QualifiedName> = self.types_with_defaults(project);
        project
            .type_decs()
            .filter_map(
                |(name, type_dec): (QualifiedName, &TypeDec)| match type_dec {
                    TypeDec::Variant(variant) => {
                        Some((name, self.default_case(&defaults, variant)?))
                    }
                    _ => None,
                },
            )
            .collect()
    }

    /// Gets the name of each type of the `project` with a default value.
    ///
    /// # Note
    /// - A struct has one when each field that isn't optional has one.
    /// - A variant has one when one of its cases has one.
    fn types_with_defaults(&self, project: &LinkedProject) -> BTreeSet<QualifiedName> {
        fixed_point_names(
            project,
            |defaults: &BTreeSet<QualifiedName>, type_dec: &TypeDec| {
                self.has_default(defaults, type_dec)
            },
        )
    }

    /// Checks if the `type_dec` has a default value, when the `defaults` have one.
    fn has_default(&self, defaults: &BTreeSet<QualifiedName>, type_dec: &TypeDec) -> bool {
        match type_dec {
            TypeDec::Struct(structure) => structure.fields().iter().all(|field: &StructField| {
                field.is_optional() || self.has_default_value(defaults, field.type_tag())
            }),
            TypeDec::Variant(variant) => self.default_case(defaults, variant).is_some(),
            TypeDec::Message(_) | TypeDec::Enum(_) | TypeDec::Service(_) => true,
        }
    }

    /// Gets the index of the first case of the `variant` with a default value.
    fn default_case(&self, defaults: &BTreeSet<QualifiedName>, variant: &Variant) -> Option<usize> {
        variant.cases().iter().position(|case: &VariantCase| {
            case.type_tag()
                .is_none_or(|type_tag: &TypeTag| self.has_default_value(defaults, type_tag))
        })
    }

    /// Checks if the `type_tag` has a default value, when the `defaults` have one.
    ///
    /// # Note
    /// - A collection or an optional value is empty by default.
    fn has_default_value(&self, defaults: &BTreeSet<QualifiedName>, type_tag: &TypeTag) -> bool {
        match type_tag {
            TypeTag::Named(name) => defaults.contains(name),
            TypeTag::Array { base, .. } => self.has_default_value(defaults, base),
            TypeTag::General(_)
            | TypeTag::Integer(_)
            | TypeTag::Float(_)
            | TypeTag::Time(_)
            | TypeTag::List { .. }
            | TypeTag::Set { .. }
            | TypeTag::Map { .. }
            | TypeTag::Option { .. } => true,
        }
    }
}
