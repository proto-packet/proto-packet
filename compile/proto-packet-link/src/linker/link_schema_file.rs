use crate::{LinkError, ProjectLinker};
use proto_packet_tree::{
    Import, MessageField, ModPath, QualifiedName, SchemaFile, ServiceCall, StructField, TypeDec,
    TypeName, TypeTag, VariantCase, WithCallName, WithCaseName, WithFieldName, WithQualifiedName,
    WithTypeName, WithTypeTag,
};
use std::collections::{BTreeMap, BTreeSet};

/// A named type of a type tag that can't be linked.
enum Unlinked {
    /// The type isn't declared.
    Unresolved(QualifiedName),

    /// The type is a service.
    Service(QualifiedName),
}

impl ProjectLinker {
    //! Schema Files

    /// Links the `schema_file` with the `mod_path`.
    ///
    /// # Note
    /// - The `declared` names are of every type, & the `services` are the ones of services.
    /// - The imports are taken, since every named type gets its mod path.
    /// - Only the type tags of the fields, the cases & the calls are set, so no name changes.
    pub(crate) fn link_schema_file(
        &self,
        declared: &BTreeSet<QualifiedName>,
        services: &BTreeSet<QualifiedName>,
        mod_path: &ModPath,
        schema_file: &mut SchemaFile,
    ) -> Result<(), LinkError> {
        let imports: Vec<Import> = schema_file.take_imports();
        self.check_imports(declared, services, mod_path, &imports)?;
        let names: BTreeMap<TypeName, QualifiedName> =
            self.local_names(mod_path, schema_file, &imports);
        let linked: Vec<TypeTag> =
            self.linked_type_tags(declared, services, &names, mod_path, schema_file)?;
        for (type_tag, linked) in schema_file.type_tags_mut().zip(linked) {
            *type_tag = linked;
        }
        Ok(())
    }

    /// Checks that each of the `imports` names a `declared` type that isn't one of the `services`.
    fn check_imports(
        &self,
        declared: &BTreeSet<QualifiedName>,
        services: &BTreeSet<QualifiedName>,
        mod_path: &ModPath,
        imports: &[Import],
    ) -> Result<(), LinkError> {
        for import in imports {
            let qualified_name: QualifiedName = import.qualified_name().into_owned();
            if !declared.contains(&qualified_name) {
                let mod_path: ModPath = mod_path.clone();
                return Err(LinkError::UnresolvedImport {
                    mod_path,
                    qualified_name,
                });
            }
            if services.contains(&qualified_name) {
                let mod_path: ModPath = mod_path.clone();
                return Err(LinkError::ImportedService {
                    mod_path,
                    qualified_name,
                });
            }
        }
        Ok(())
    }

    /// Gets the names the `schema_file` can use without a mod path, with the names they resolve to.
    ///
    /// # Note
    /// - A type the schema file declares gets the `mod_path` of the schema file.
    /// - An imported type is the type name of the import.
    fn local_names(
        &self,
        mod_path: &ModPath,
        schema_file: &SchemaFile,
        imports: &[Import],
    ) -> BTreeMap<TypeName, QualifiedName> {
        schema_file
            .type_decs()
            .iter()
            .map(|type_dec: &TypeDec| {
                (
                    type_dec.type_name().into_owned(),
                    QualifiedName::from_parts(mod_path.to_ref(), type_dec.type_name()),
                )
            })
            .chain(imports.iter().map(|import: &Import| {
                (
                    import.type_name().into_owned(),
                    import.qualified_name().into_owned(),
                )
            }))
            .collect()
    }

    /// Gets the linked type tag of each field, each case & each call of the `schema_file`.
    ///
    /// # Note
    /// - The type tags are in the order of [SchemaFile::type_tags_mut].
    fn linked_type_tags(
        &self,
        declared: &BTreeSet<QualifiedName>,
        services: &BTreeSet<QualifiedName>,
        names: &BTreeMap<TypeName, QualifiedName>,
        mod_path: &ModPath,
        schema_file: &SchemaFile,
    ) -> Result<Vec<TypeTag>, LinkError> {
        let mut linked: Vec<TypeTag> = Vec::default();
        for type_dec in schema_file.type_decs() {
            for (member_name, type_tag) in self.typed_members(type_dec) {
                let type_tag: TypeTag = self
                    .link_type_tag(declared, services, names, type_tag)
                    .map_err(|unlinked: Unlinked| {
                        self.unlinked_error(mod_path, type_dec, member_name, unlinked)
                    })?;
                linked.push(type_tag);
            }
        }
        Ok(linked)
    }

    /// Creates the error of the `member_name` of the `type_dec` with a type that is `unlinked`.
    fn unlinked_error(
        &self,
        mod_path: &ModPath,
        type_dec: &TypeDec,
        member_name: &str,
        unlinked: Unlinked,
    ) -> LinkError {
        let mod_path: ModPath = mod_path.clone();
        let type_name: TypeName = type_dec.type_name().into_owned();
        let member_name: String = member_name.to_string();
        match unlinked {
            Unlinked::Unresolved(qualified_name) => LinkError::UnresolvedType {
                mod_path,
                type_name,
                member_name,
                qualified_name,
            },
            Unlinked::Service(qualified_name) => LinkError::ServiceAsType {
                mod_path,
                type_name,
                member_name,
                qualified_name,
            },
        }
    }

    /// Gets the name & the type tag of each field, each case or each call of the `type_dec`.
    ///
    /// # Note
    /// - A call has its request & then its response.
    fn typed_members<'a>(&self, type_dec: &'a TypeDec) -> Vec<(&'a str, &'a TypeTag)> {
        match type_dec {
            TypeDec::Struct(structure) => structure
                .fields()
                .iter()
                .map(|field: &StructField| (field.field_name().value(), field.type_tag()))
                .collect(),
            TypeDec::Message(message) => message
                .fields()
                .iter()
                .map(|field: &MessageField| (field.field_name().value(), field.type_tag()))
                .collect(),
            TypeDec::Enum(_) => Vec::default(),
            TypeDec::Variant(variant) => variant
                .cases()
                .iter()
                .map(|case: &VariantCase| (case.case_name().value(), case.type_tag()))
                .collect(),
            TypeDec::Service(service) => service
                .calls()
                .iter()
                .flat_map(|call: &ServiceCall| {
                    let call_name: &str = call.call_name().value();
                    [(call_name, call.request()), (call_name, call.response())]
                })
                .collect(),
        }
    }

    /// Links the `type_tag`, by giving each named type in it its mod path.
    ///
    /// # Note
    /// - Fails with the first named type that isn't `declared` or is one of the `services`.
    fn link_type_tag(
        &self,
        declared: &BTreeSet<QualifiedName>,
        services: &BTreeSet<QualifiedName>,
        names: &BTreeMap<TypeName, QualifiedName>,
        type_tag: &TypeTag,
    ) -> Result<TypeTag, Unlinked> {
        let link = |base: &TypeTag| self.link_type_tag(declared, services, names, base);
        match type_tag {
            TypeTag::Named(name) => match self.resolve(names, name) {
                Some(resolved) if services.contains(resolved.value()) => {
                    Err(Unlinked::Service(resolved))
                }
                Some(resolved) if declared.contains(resolved.value()) => {
                    Ok(TypeTag::Named(resolved))
                }
                _ => Err(Unlinked::Unresolved(name.clone())),
            },
            TypeTag::List { base } => Ok(link(base)?.to_list()),
            TypeTag::Array { len, base } => Ok(link(base)?.to_array(*len)),
            TypeTag::Map { key, value } => Ok(TypeTag::map(link(key)?, link(value)?)),
            TypeTag::Option { base } => Ok(link(base)?.to_option()),
            TypeTag::General(_) | TypeTag::Integer(_) | TypeTag::Float(_) | TypeTag::Time(_) => {
                Ok(type_tag.clone())
            }
        }
    }

    /// Resolves the `name` to a name with a mod path, where the `names` have no mod path.
    ///
    /// # Note
    /// - A name with a mod path is used as it is.
    fn resolve(
        &self,
        names: &BTreeMap<TypeName, QualifiedName>,
        name: &QualifiedName,
    ) -> Option<QualifiedName> {
        if name.mod_path().is_some() {
            Some(name.clone())
        } else {
            names.get(name.to_ref().type_name().value()).cloned()
        }
    }
}
