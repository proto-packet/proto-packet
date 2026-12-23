use crate::csharp::{CSharpGenerator, Namespaces};
use crate::{GenError, NameErrors};
use proto_packet_tree::{
    DependencyFile, LinkedProject, QualifiedName, SchemaFile, TypeDec, WithTypeName,
};
use std::collections::BTreeMap;

impl CSharpGenerator {
    //! Check Names

    /// Checks that the names of the linked `project` don't conflict in the generated code.
    ///
    /// # Note
    /// - A name that only conflicts with a generated name gets a trailing `_`. (ex: `Equals_`)
    pub(crate) fn check_names(&self, project: &LinkedProject) -> Result<(), GenError> {
        let namespaces: Namespaces = self.namespaces(project)?;
        self.check_dependency_types(project, &namespaces)?;
        for (mod_path, schema_file) in project.schema_files() {
            let errors: NameErrors<'_> = NameErrors::new(Self::LANGUAGE, mod_path);
            self.check_type_names(errors, schema_file)?;
            for type_dec in schema_file.type_decs() {
                self.check_member_names(errors, type_dec)?;
            }
        }
        Ok(())
    }

    /// Checks that no type of the `project` makes the full name of a type of a dependency.
    fn check_dependency_types(
        &self,
        project: &LinkedProject,
        namespaces: &Namespaces,
    ) -> Result<(), GenError> {
        let mut dependency_types: BTreeMap<String, QualifiedName> = BTreeMap::default();
        for (mod_path, file) in project.dependency_files() {
            let file: &DependencyFile = file;
            if !file.is_direct() {
                continue;
            }
            let namespace: String = namespaces.namespace(mod_path.to_ref());
            for type_dec in file.schema_file().type_decs() {
                let qualified: QualifiedName =
                    QualifiedName::from_parts(mod_path.to_ref(), type_dec.type_name());
                for ident in self.type_dec_idents(type_dec) {
                    dependency_types.insert(format!("{namespace}.{ident}"), qualified.clone());
                }
            }
        }
        for (mod_path, schema_file) in project.schema_files() {
            let namespace: String = namespaces.namespace(mod_path.to_ref());
            for type_dec in schema_file.type_decs() {
                for ident in self.type_dec_idents(type_dec) {
                    let full_name: String = format!("{namespace}.{ident}");
                    if let Some(dependency_type) = dependency_types.remove(full_name.as_str()) {
                        return Err(GenError::DependencyTypeConflict {
                            language: Self::LANGUAGE,
                            mod_path: mod_path.clone(),
                            type_name: type_dec.type_name().into(),
                            dependency_type,
                            name: full_name,
                        });
                    }
                }
            }
        }
        Ok(())
    }

    /// Checks that the types of the `schema_file` and their files don't have the same name.
    ///
    /// # Note
    /// - No class can be named like one of its members.
    /// - Each type declaration has many types. (see [Self::type_dec_idents])
    fn check_type_names(
        &self,
        errors: NameErrors<'_>,
        schema_file: &SchemaFile,
    ) -> Result<(), GenError> {
        let type_decs: &[TypeDec] = schema_file.type_decs();
        let is_reserved = |type_dec: &&TypeDec| self.is_reserved_type_ident(type_dec);
        if let Some(type_dec) = type_decs.iter().find(is_reserved) {
            return Err(errors.reserved_type(type_dec.type_name()));
        }
        errors.check_types(type_decs.iter().flat_map(|type_dec: &TypeDec| {
            self.type_dec_idents(type_dec)
                .into_iter()
                .map(|name: String| (type_dec.type_name(), name))
        }))?;
        errors.check_type_files(
            type_decs.iter().map(|type_dec: &TypeDec| {
                (type_dec.type_name(), self.type_dec_file_name(type_dec))
            }),
        )
    }
}
