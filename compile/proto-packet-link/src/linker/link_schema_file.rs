use crate::{LinkError, LinkWarning, ProjectLinker};
use proto_packet_tree::{
    Import, ModPath, QualifiedName, SchemaFile, TypeDec, TypeName, TypeNameRef, TypeTag,
    WithQualifiedName, WithTypeName,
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

    /// Links the `schema_file` with the `mod_path`. Returns the warnings of its unused imports.
    ///
    /// # Note
    /// - The `declared` names are of every type of the project, and whether the type is a service.
    /// - The imports are taken, since every named type gets its mod path.
    /// - Only the type tags of the fields, the cases and the calls are set, so no name changes.
    /// - An import is used when a type tag names its type without a mod path.
    pub(crate) fn link_schema_file(
        &self,
        declared: &BTreeMap<QualifiedName, bool>,
        mod_path: &ModPath,
        schema_file: &mut SchemaFile,
    ) -> Result<Vec<LinkWarning>, LinkError> {
        let imports: Vec<Import> = schema_file.take_imports();
        self.check_imports(declared, mod_path, &imports)?;
        let names: BTreeMap<TypeName, QualifiedName> =
            self.local_names(mod_path, schema_file, &imports);
        let mut used: BTreeSet<TypeName> = BTreeSet::default();
        schema_file.try_map_type_tags(
            |type_name: TypeNameRef<'_>, member_name: &str, type_tag: &TypeTag| {
                self.link_type_tag(declared, &names, &mut used, type_tag)
                    .map_err(|unlinked: Unlinked| {
                        self.member_error(mod_path, type_name, member_name, unlinked)
                    })
            },
        )?;
        Ok(self.unused_imports(mod_path, &imports, &used))
    }

    /// Gets the warning of each of the `imports` whose type name isn't `used`.
    fn unused_imports(
        &self,
        mod_path: &ModPath,
        imports: &[Import],
        used: &BTreeSet<TypeName>,
    ) -> Vec<LinkWarning> {
        imports
            .iter()
            .filter(|import: &&Import| !used.contains(import.type_name().value()))
            .map(|import: &Import| LinkWarning::UnusedImport {
                mod_path: mod_path.clone(),
                qualified_name: import.qualified_name().into_owned(),
                local_name: import.type_name().into_owned(),
            })
            .collect()
    }

    /// Checks that each of the `imports` names a `declared` type that isn't a service.
    fn check_imports(
        &self,
        declared: &BTreeMap<QualifiedName, bool>,
        mod_path: &ModPath,
        imports: &[Import],
    ) -> Result<(), LinkError> {
        for import in imports {
            self.check_declared(declared, import.qualified_name().into_owned())
                .map_err(|unlinked: Unlinked| self.import_error(mod_path, unlinked))?;
        }
        Ok(())
    }

    /// Checks that the `name` is a `declared` type that isn't a service.
    fn check_declared(
        &self,
        declared: &BTreeMap<QualifiedName, bool>,
        name: QualifiedName,
    ) -> Result<QualifiedName, Unlinked> {
        match declared.get(&name).copied() {
            Some(false) => Ok(name),
            Some(true) => Err(Unlinked::Service(name)),
            None => Err(Unlinked::Unresolved(name)),
        }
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

    /// Creates the error of the `unlinked` import of the schema file with the `mod_path`.
    fn import_error(&self, mod_path: &ModPath, unlinked: Unlinked) -> LinkError {
        let mod_path: ModPath = mod_path.clone();
        match unlinked {
            Unlinked::Unresolved(qualified_name) => LinkError::UnresolvedImport {
                mod_path,
                qualified_name,
            },
            Unlinked::Service(qualified_name) => LinkError::ImportedService {
                mod_path,
                qualified_name,
            },
        }
    }

    /// Creates the error of the member with the `member_name` and the `unlinked` type.
    ///
    /// # Note
    /// - The member is of the type with the `type_name`.
    fn member_error(
        &self,
        mod_path: &ModPath,
        type_name: TypeNameRef<'_>,
        member_name: &str,
        unlinked: Unlinked,
    ) -> LinkError {
        let mod_path: ModPath = mod_path.clone();
        let type_name: TypeName = type_name.into_owned();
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

    /// Links the `type_tag`, by giving each named type in it its mod path.
    ///
    /// # Note
    /// - Fails with the first named type that isn't `declared` or is a service.
    /// - Each local name the `type_tag` uses is added to the `used` names.
    fn link_type_tag(
        &self,
        declared: &BTreeMap<QualifiedName, bool>,
        names: &BTreeMap<TypeName, QualifiedName>,
        used: &mut BTreeSet<TypeName>,
        type_tag: &TypeTag,
    ) -> Result<TypeTag, Unlinked> {
        let mut link = |base: &TypeTag| self.link_type_tag(declared, names, used, base);
        match type_tag {
            TypeTag::Named(name) => {
                let resolved: QualifiedName = self
                    .resolve(names, used, name)
                    .ok_or_else(|| Unlinked::Unresolved(name.clone()))?;
                Ok(TypeTag::Named(self.check_declared(declared, resolved)?))
            }
            TypeTag::List { base } => Ok(link(base)?.to_list()),
            TypeTag::Array { len, base } => Ok(link(base)?.to_array(*len)),
            TypeTag::Set { base } => Ok(link(base)?.to_set()),
            TypeTag::Map { key, value } => Ok(TypeTag::map(link(key)?, link(value)?)),
            TypeTag::Option { base } => Ok(link(base)?.to_option()),
            TypeTag::General(_)
            | TypeTag::Integer(_)
            | TypeTag::Float(_)
            | TypeTag::Fixed(_)
            | TypeTag::Probability(_)
            | TypeTag::Time(_) => Ok(type_tag.clone()),
        }
    }

    /// Resolves the `name` to a name with a mod path, with the local `names` of the schema file.
    ///
    /// # Note
    /// - A name with a mod path is used as it is.
    /// - A local name that resolves is added to the `used` names.
    fn resolve(
        &self,
        names: &BTreeMap<TypeName, QualifiedName>,
        used: &mut BTreeSet<TypeName>,
        name: &QualifiedName,
    ) -> Option<QualifiedName> {
        if name.mod_path().is_some() {
            return Some(name.clone());
        }
        let type_name: TypeName = name.to_ref().type_name().into_owned();
        let resolved: QualifiedName = names.get(&type_name)?.clone();
        used.insert(type_name);
        Some(resolved)
    }
}
