use crate::cpp::{CppGenerator, Deprecated, ProjectContext, VariantIncludes};
use crate::{
    GenError, ProjectLayout, ProjectLevels, ServiceClients, fixed_point_names,
    has_deprecated_member, member_types, named_type_by_value, named_types, used_services,
    used_types,
};
use proto_packet_tree::{
    GeneralType, LinkedProject, ModPath, QualifiedName, StructField, TypeDec, TypeTag, Variant,
    VariantCase, WithDeprecated, WithTypeName, WithTypeTag,
};
use std::collections::{BTreeMap, BTreeSet};

impl CppGenerator {
    //! Project Context

    /// Creates the context of the linked `project`.
    ///
    /// # Errors
    /// - A direct dependency has no C++ package in its own config file.
    pub(crate) fn project_context(
        &self,
        project: &LinkedProject,
    ) -> Result<ProjectContext, GenError> {
        let mut dependency_packages: BTreeMap<String, String> = BTreeMap::default();
        for mount in project.mounts() {
            let package: &str = project
                .mount_package(mount.to_ref(), Self::LANGUAGE.config_mod())
                .ok_or_else(|| GenError::MissingPackage {
                    language: Self::LANGUAGE,
                    mount: ModPath::from(mount.to_ref()),
                })?;
            dependency_packages.insert(mount.value().to_string(), package.to_string());
        }
        let layout: ProjectLayout = ProjectLayout::new(project);
        let self_built: BTreeSet<QualifiedName> = self.self_built_types(project, &layout);
        let variant_includes: BTreeMap<QualifiedName, VariantIncludes> =
            self.variant_includes(project, &layout);
        Ok(ProjectContext::new(
            layout,
            ProjectLevels::new(project),
            self.type_names(project),
            self.default_cases(project),
            variant_includes,
            self.first_cases(project),
            self_built,
        )
        .with_clients(ServiceClients::new(project))
        .with_dependency_packages(dependency_packages)
        .with_deprecated(self.deprecated_types(project)))
    }

    /// Gets the C++ name of each type of the `project` and its dependencies with a `cpp.name` config.
    fn type_names(&self, project: &LinkedProject) -> BTreeMap<QualifiedName, String> {
        let mut type_names: BTreeMap<QualifiedName, String> = BTreeMap::default();
        for (name, type_dec) in project.all_type_decs() {
            let cpp_name: &str = Self::LANGUAGE.type_name(type_dec);
            if cpp_name != name.type_name().value() {
                type_names.insert(name, cpp_name.to_string());
            }
        }
        type_names
    }
}

impl CppGenerator {
    //! Deprecated

    /// Gets the deprecated types of the `project`, and the types whose code uses one.
    ///
    /// # Note
    /// - The code of a type uses the type, its members and the types it names.
    /// - It uses the cases of an enum it names too, since a default value is a case.
    fn deprecated_types(&self, project: &LinkedProject) -> Deprecated {
        let types: BTreeSet<QualifiedName> = project
            .all_type_decs()
            .filter(|(_, type_dec): &(QualifiedName, &TypeDec)| type_dec.is_deprecated())
            .map(|(name, _): (QualifiedName, &TypeDec)| name)
            .collect();
        let is_used = |name: &QualifiedName| -> bool {
            types.contains(name)
                || project
                    .type_dec_with_name(name.to_ref())
                    .is_some_and(|type_dec: &TypeDec| {
                        matches!(type_dec, TypeDec::Enum(_)) && has_deprecated_member(type_dec)
                    })
        };
        let users: BTreeSet<QualifiedName> = project
            .type_decs()
            .filter(|(_, type_dec): &(QualifiedName, &TypeDec)| {
                type_dec.is_deprecated()
                    || has_deprecated_member(type_dec)
                    || used_types(type_dec)
                        .into_iter()
                        .flat_map(named_types)
                        .chain(used_services(type_dec))
                        .any(is_used)
            })
            .map(|(name, _): (QualifiedName, &TypeDec)| name)
            .collect();
        Deprecated { types, users }
    }
}

impl CppGenerator {
    //! Self-Built Types

    /// Gets the name of each type of the `project` that is its own builder, with the `layout`.
    ///
    /// # Note
    /// - A plain struct holds only fixed-size numbers, enums and self-built types.
    /// - It may hold them in arrays and options.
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
            TypeTag::General(general) => !matches!(
                general,
                GeneralType::String | GeneralType::Bitset | GeneralType::BigInt
            ),
            TypeTag::Integer(_)
            | TypeTag::Float(_)
            | TypeTag::Fixed(_)
            | TypeTag::Probability(_)
            | TypeTag::Time(_) => true,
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

    /// Gets the C++ name of the first case of each enum of the `project` and its dependencies.
    fn first_cases(&self, project: &LinkedProject) -> BTreeMap<QualifiedName, String> {
        project
            .all_type_decs()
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
    /// - A type gets a default value only from the types that have one already.
    /// - So a variant keeps the case it gets first, since an earlier case may lead back to it.
    fn default_cases(&self, project: &LinkedProject) -> BTreeMap<QualifiedName, usize> {
        let mut defaults: BTreeSet<QualifiedName> = BTreeSet::default();
        let mut cases: BTreeMap<QualifiedName, usize> = BTreeMap::default();
        let mut is_added: bool = true;
        while is_added {
            is_added = false;
            for (name, type_dec) in project.all_type_decs() {
                if defaults.contains(&name) || !self.has_default(&defaults, type_dec) {
                    continue;
                }
                if let TypeDec::Variant(variant) = type_dec
                    && let Some(case) = self.default_case(&defaults, variant)
                {
                    cases.insert(name.clone(), case);
                }
                is_added |= defaults.insert(name);
            }
        }
        cases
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
            | TypeTag::Fixed(_)
            | TypeTag::Probability(_)
            | TypeTag::Time(_)
            | TypeTag::List { .. }
            | TypeTag::Set { .. }
            | TypeTag::Map { .. }
            | TypeTag::Option { .. } => true,
        }
    }
}

impl CppGenerator {
    //! Variant Includes

    /// Gets the types the declaration header of each variant of the `project` can include.
    ///
    /// # Note
    /// - The initializer of the value of a variant needs each type its cases hold to be complete.
    /// - That is each type they hold through other types too, and through boxes and collections.
    /// - A type that leads back to the variant by value can't be included before it.
    /// - A type leads back through the included types too, so no headers include each other.
    fn variant_includes(
        &self,
        project: &LinkedProject,
        layout: &ProjectLayout,
    ) -> BTreeMap<QualifiedName, VariantIncludes> {
        let held: BTreeMap<QualifiedName, BTreeSet<QualifiedName>> = project
            .type_decs()
            .filter(|(_, type_dec): &(QualifiedName, &TypeDec)| {
                matches!(type_dec, TypeDec::Variant(_))
            })
            .map(|(name, type_dec): (QualifiedName, &TypeDec)| {
                let mut types: BTreeSet<QualifiedName> = self.held_types(project, layout, type_dec);
                types.remove(&name);
                (name, types)
            })
            .collect();
        held.iter()
            .map(
                |(name, types): (&QualifiedName, &BTreeSet<QualifiedName>)| {
                    let includes: BTreeSet<QualifiedName> = types
                        .iter()
                        .filter(|dep: &&QualifiedName| {
                            !self.leads_to(project, layout, &held, dep, name)
                        })
                        .cloned()
                        .collect();
                    let is_complete: bool = includes.len() == types.len();
                    (name.clone(), VariantIncludes::new(includes, is_complete))
                },
            )
            .collect()
    }

    /// Gets the types the `type_dec` holds, through the types it holds too, but the enums.
    fn held_types(
        &self,
        project: &LinkedProject,
        layout: &ProjectLayout,
        type_dec: &TypeDec,
    ) -> BTreeSet<QualifiedName> {
        let mut held: BTreeSet<QualifiedName> = BTreeSet::default();
        let mut next: Vec<&TypeDec> = vec![type_dec];
        while let Some(type_dec) = next.pop() {
            for (type_tag, _) in member_types(type_dec) {
                for name in named_types(type_tag) {
                    if !layout.enums().contains(name)
                        && held.insert(name.clone())
                        && project.type_mount(name.to_ref()).is_none()
                    {
                        next.extend(project.type_dec_with_name(name.to_ref()));
                    }
                }
            }
        }
        held
    }

    /// Checks if the type `from` leads to `to`, by the types held by value and the `includes`.
    fn leads_to(
        &self,
        project: &LinkedProject,
        layout: &ProjectLayout,
        includes: &BTreeMap<QualifiedName, BTreeSet<QualifiedName>>,
        from: &QualifiedName,
        to: &QualifiedName,
    ) -> bool {
        let mut is_seen: BTreeSet<&QualifiedName> = BTreeSet::default();
        let mut next: Vec<&QualifiedName> = vec![from];
        while let Some(name) = next.pop() {
            if name == to {
                return true;
            }
            if !is_seen.insert(name) {
                continue;
            }
            if let Some(type_dec) = project.type_dec_with_name(name.to_ref()) {
                for (type_tag, is_boxed) in member_types(type_dec) {
                    if !layout.is_held_boxed(is_boxed, type_tag)
                        && let Some(held) = named_type_by_value(type_tag)
                    {
                        next.push(held);
                    }
                }
            }
            next.extend(includes.get(name).into_iter().flatten());
        }
        false
    }
}
