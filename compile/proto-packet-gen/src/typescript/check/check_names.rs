use crate::typescript::ScriptGenerator;
use crate::{GenError, NameErrors, service_names};
use proto_packet_tree::{
    CaseNameRef, DependencyFile, FieldNameRef, LinkedProject, MessageField, ModNameRef, ModPath,
    QualifiedName, SchemaFile, ServiceCall, StructField, SubService, TypeDec, TypeNameRef, TypeTag,
    WithCaseName, WithConfig, WithFieldName, WithTypeName, WithTypeTag,
};
use std::collections::BTreeMap;

impl ScriptGenerator {
    //! Check Names

    /// Checks that the names of the `project` don't make the same name in the generated code.
    ///
    /// # Note
    /// - The types of a schema file are in one module, so their names differ.
    /// - The fields of a struct or a message are properties of one object, so their names differ.
    /// - So do the methods of the elements of its lists, arrays, sets and maps. (ex: `setNamesAt`)
    /// - The cases of an enum or a variant are strings of one type, so their names differ.
    /// - The calls of a service are methods of one interface, so their names differ.
    /// - The sub-services of a service are getters of its client, so their names differ too.
    /// - The members of the JSON types have their schema names, which differ already.
    pub(crate) fn check_names(&self, project: &LinkedProject) -> Result<(), GenError> {
        self.check_dependencies(project)?;
        for (mod_path, schema_file) in project.schema_files() {
            let errors: NameErrors<'_> = NameErrors::new(self.language(), mod_path);
            self.check_type_names(errors, schema_file)?;
            if self.is_json_types() {
                continue;
            }
            for type_dec in schema_file.type_decs() {
                self.check_member_names(errors, type_dec)?;
            }
        }
        Ok(())
    }

    /// Checks that each direct dependency has a package and no type conflicts with it.
    fn check_dependencies(&self, project: &LinkedProject) -> Result<(), GenError> {
        for mount in project.mounts() {
            let _package: &str = self.dependency_package(project, mount.to_ref())?;
        }
        let Some(root) = self.package() else {
            return Ok(());
        };
        let mut dependency_types: BTreeMap<String, QualifiedName> = BTreeMap::default();
        for (mod_path, file) in project.dependency_files() {
            let file: &DependencyFile = file;
            if !file.is_direct() {
                continue;
            }
            let module: String = self
                .dependency_import_path(project, mod_path.to_ref())
                .expect("checked above");
            for type_dec in file.schema_file().type_decs() {
                let qualified: QualifiedName =
                    QualifiedName::from_parts(mod_path.to_ref(), type_dec.type_name());
                for name in self.type_dec_names(type_dec) {
                    dependency_types.insert(format!("{module}.{name}"), qualified.clone());
                }
            }
        }
        for (mod_path, schema_file) in project.schema_files() {
            let path: String = mod_path
                .mod_names()
                .map(|name: ModNameRef<'_>| name.value())
                .collect::<Vec<&str>>()
                .join("/");
            let module: String = format!("{root}/{path}");
            for type_dec in schema_file.type_decs() {
                for name in self.type_dec_names(type_dec) {
                    let full_name: String = format!("{module}.{name}");
                    if let Some(dependency_type) = dependency_types.remove(full_name.as_str()) {
                        return Err(GenError::DependencyTypeConflict {
                            language: self.language(),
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

    /// Gets the package of the dependency mounted on `mount`.
    fn dependency_package<'a>(
        &self,
        project: &'a LinkedProject,
        mount: ModNameRef<'_>,
    ) -> Result<&'a str, GenError> {
        project
            .mount_package(mount, self.language().config_mod())
            .ok_or_else(|| GenError::MissingPackage {
                language: self.language(),
                mount: ModPath::from(mount),
            })
    }

    /// Checks that the types of the `schema_file` don't make the same name.
    ///
    /// # Note
    /// - A service makes the names of its interface, the class that dispatches it and its client.
    /// - A struct, a message or a variant makes the names of its forms too. (ex: `PointRef`)
    fn check_type_names(
        &self,
        errors: NameErrors<'_>,
        schema_file: &SchemaFile,
    ) -> Result<(), GenError> {
        errors.check_types(
            schema_file
                .type_decs()
                .iter()
                .flat_map(|type_dec: &TypeDec| {
                    self.type_dec_names(type_dec)
                        .into_iter()
                        .map(|name: String| (type_dec.type_name(), name))
                }),
        )
    }

    /// Checks that the members of the `type_dec` don't make the same name.
    fn check_member_names(
        &self,
        errors: NameErrors<'_>,
        type_dec: &TypeDec,
    ) -> Result<(), GenError> {
        let type_name: TypeNameRef<'_> = type_dec.type_name();
        match type_dec {
            TypeDec::Struct(structure) => errors.check_fields(
                type_name,
                self.field_names(structure.fields(), StructField::base_type_tag),
            ),
            TypeDec::Message(message) => errors.check_fields(
                type_name,
                self.field_names(message.fields(), MessageField::type_tag),
            ),
            TypeDec::Enum(enumeration) => {
                errors.check_cases(type_name, self.case_names(enumeration.cases()))
            }
            TypeDec::Variant(variant) => {
                errors.check_cases(type_name, self.case_names(variant.cases()))
            }
            TypeDec::Service(service) => errors.check_calls(
                type_name,
                service_names(
                    service,
                    |call: &ServiceCall| self.call_name(call),
                    |sub_service: &SubService| self.call_name(sub_service),
                ),
            ),
        }
    }

    /// Gets the names in the code of each of the `fields`, with its name in the schema.
    ///
    /// # Note
    /// - A field is a property, and a list, an array, a set or a map has the methods of its
    ///   elements too.
    /// - The `type_tag` fn gets the type of a field, without the `option` of an optional struct field.
    fn field_names<'a, F, T>(&self, fields: &'a [F], type_tag: T) -> Vec<(FieldNameRef<'a>, String)>
    where
        F: WithConfig + WithFieldName,
        T: Fn(&'a F) -> &'a TypeTag,
    {
        fields
            .iter()
            .flat_map(|field: &'a F| {
                let name: String = self.field_name(field);
                let methods: Vec<String> =
                    self.element_setter_names(name.as_str(), type_tag(field));
                std::iter::once(name)
                    .chain(methods)
                    .map(|name: String| (field.field_name(), name))
                    .collect::<Vec<(FieldNameRef<'a>, String)>>()
            })
            .collect()
    }

    /// Gets the name in the code of each of the `cases`, with its name in the schema.
    fn case_names<'a, C>(&self, cases: &'a [C]) -> Vec<(CaseNameRef<'a>, String)>
    where
        C: WithConfig + WithCaseName,
    {
        cases
            .iter()
            .map(|case: &C| (case.case_name(), self.case_name(case).to_string()))
            .collect()
    }
}
