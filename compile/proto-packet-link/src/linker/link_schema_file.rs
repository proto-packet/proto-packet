use crate::{LinkError, ProjectLinker};
use proto_packet_tree::{
    Import, MessageField, ModPath, QualifiedName, SchemaFile, StructField, TypeDec, TypeName,
    TypeTag, VariantCase, WithCaseName, WithFieldName, WithQualifiedName, WithTypeName,
    WithTypeTag,
};
use std::collections::{BTreeMap, BTreeSet};

impl ProjectLinker {
    //! Schema Files

    /// Links the `schema_file` with the `mod_path`, where the `declared` names are of every type.
    ///
    /// # Note
    /// - The imports are taken, since every named type gets its mod path.
    /// - Only the type tags of the fields & the cases are set, so no name in the file changes.
    pub(crate) fn link_schema_file(
        &self,
        declared: &BTreeSet<QualifiedName>,
        mod_path: &ModPath,
        schema_file: &mut SchemaFile,
    ) -> Result<(), LinkError> {
        let imports: Vec<Import> = schema_file.take_imports();
        if let Some(import) = self.unresolved_import(declared, &imports) {
            return Err(LinkError::UnresolvedImport {
                mod_path: mod_path.clone(),
                qualified_name: import.qualified_name().into_owned(),
            });
        }
        let names: BTreeMap<TypeName, QualifiedName> =
            self.local_names(mod_path, schema_file, &imports);
        let linked: Vec<TypeTag> =
            self.linked_type_tags(declared, &names, mod_path, schema_file)?;
        for (type_tag, linked) in schema_file.type_tags_mut().zip(linked) {
            *type_tag = linked;
        }
        Ok(())
    }

    /// Gets the first of the `imports` that doesn't name a `declared` type.
    fn unresolved_import<'a>(
        &self,
        declared: &BTreeSet<QualifiedName>,
        imports: &'a [Import],
    ) -> Option<&'a Import> {
        imports
            .iter()
            .find(|import: &&Import| !declared.contains(import.qualified_name().value()))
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

    /// Gets the linked type tag of each field & each case of the `schema_file`.
    ///
    /// # Note
    /// - The type tags are in the order of [SchemaFile::type_tags_mut].
    fn linked_type_tags(
        &self,
        declared: &BTreeSet<QualifiedName>,
        names: &BTreeMap<TypeName, QualifiedName>,
        mod_path: &ModPath,
        schema_file: &SchemaFile,
    ) -> Result<Vec<TypeTag>, LinkError> {
        let mut linked: Vec<TypeTag> = Vec::default();
        for type_dec in schema_file.type_decs() {
            for (member_name, type_tag) in self.typed_members(type_dec) {
                let type_tag: TypeTag = self.link_type_tag(declared, names, type_tag).map_err(
                    |qualified_name: QualifiedName| LinkError::UnresolvedType {
                        mod_path: mod_path.clone(),
                        type_name: type_dec.type_name().into_owned(),
                        member_name: member_name.to_string(),
                        qualified_name,
                    },
                )?;
                linked.push(type_tag);
            }
        }
        Ok(linked)
    }

    /// Gets the name & the type tag of each field or each case of the `type_dec`.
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
        }
    }

    /// Links the `type_tag`, by giving each named type in it its mod path.
    ///
    /// # Note
    /// - Fails with the first named type that isn't `declared`.
    fn link_type_tag(
        &self,
        declared: &BTreeSet<QualifiedName>,
        names: &BTreeMap<TypeName, QualifiedName>,
        type_tag: &TypeTag,
    ) -> Result<TypeTag, QualifiedName> {
        let link = |base: &TypeTag| self.link_type_tag(declared, names, base);
        match type_tag {
            TypeTag::Named(name) => match self.resolve(names, name) {
                Some(resolved) if declared.contains(resolved.value()) => {
                    Ok(TypeTag::Named(resolved))
                }
                _ => Err(name.clone()),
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
