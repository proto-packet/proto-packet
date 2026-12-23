use crate::cpp::CppGenerator;
use crate::{GenError, NameErrors, service_names, snake_case};
use proto_packet_tree::{
    DependencyFile, EnumCase, FieldNameRef, LinkedProject, MessageField, ModNameRef, ModPath,
    QualifiedName, SchemaFile, ServiceCall, StructField, SubService, TypeDec, TypeNameRef, TypeTag,
    VariantCase, WithCaseName, WithConfig, WithFieldName, WithTypeName, WithTypeTag,
};
use std::collections::BTreeMap;

impl CppGenerator {
    //! Check Names

    /// Checks that the names of the `project` don't conflict in C++.
    pub(crate) fn check_names(&self, project: &LinkedProject) -> Result<(), GenError> {
        self.check_dependencies(project)?;
        for (mod_path, schema_file) in project.schema_files() {
            let errors: NameErrors<'_> = NameErrors::new(Self::LANGUAGE, mod_path);
            self.check_type_names(errors, schema_file)?;
            for type_dec in schema_file.type_decs() {
                self.check_member_names(errors, type_dec)?;
            }
        }
        Ok(())
    }

    /// Checks that each direct dependency has a C++ package and no type conflicts with it.
    fn check_dependencies(&self, project: &LinkedProject) -> Result<(), GenError> {
        for mount in project.mounts() {
            let _package: &str = self.dependency_package(project, mount.to_ref())?;
        }
        let mut dependency_types: BTreeMap<String, QualifiedName> = BTreeMap::default();
        for (mod_path, file) in project.dependency_files() {
            let file: &DependencyFile = file;
            if !file.is_direct() {
                continue;
            }
            let mut mod_names = mod_path.mod_names();
            let mount: ModNameRef<'_> = mod_names
                .next()
                .expect("the schema file of a dependency is in the mod it is mounted on");
            let root: &str = self.dependency_package(project, mount)?;
            let namespace: String = self.namespace_of_mods(Some(root), mod_names);
            for type_dec in file.schema_file().type_decs() {
                let qualified: QualifiedName =
                    QualifiedName::from_parts(mod_path.to_ref(), type_dec.type_name());
                for name in self.type_dec_made_names(type_dec) {
                    dependency_types.insert(format!("{namespace}::{name}"), qualified.clone());
                }
            }
        }
        for (mod_path, schema_file) in project.schema_files() {
            let namespace: String = self.namespace(mod_path.to_ref());
            for type_dec in schema_file.type_decs() {
                for name in self.type_dec_made_names(type_dec) {
                    let full_name: String = format!("{namespace}::{name}");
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

    /// Gets the C++ root namespace of the dependency mounted on `mount`.
    fn dependency_package<'a>(
        &self,
        project: &'a LinkedProject,
        mount: ModNameRef<'_>,
    ) -> Result<&'a str, GenError> {
        project
            .mount_package(mount, Self::LANGUAGE.config_mod())
            .ok_or_else(|| GenError::MissingPackage {
                language: Self::LANGUAGE,
                mount: ModPath::from(mount),
            })
    }

    /// Gets the C++ names and header filename that the `type_dec` makes in its namespace.
    fn type_dec_made_names(&self, type_dec: &TypeDec) -> Vec<String> {
        let cpp_name: &str = Self::LANGUAGE.type_name(type_dec);
        let mut names: Vec<String> = vec![
            cpp_name.to_string(),
            format!("{}.hpp", snake_case(cpp_name)),
        ];
        let forms: &[&str] = match type_dec {
            TypeDec::Struct(_) => &["Ref", "Mut", "Buf", "View", "ViewMut", "Builder"],
            TypeDec::Message(_) | TypeDec::Variant(_) => &["Ref", "Buf", "View", "Builder"],
            TypeDec::Enum(_) | TypeDec::Service(_) => &[],
        };
        for form in forms {
            names.push(format!("{cpp_name}{form}"));
        }
        if matches!(type_dec, TypeDec::Service(_)) {
            names.push(self.dispatcher_name(cpp_name));
            names.push(self.client_name(cpp_name));
        }
        names
    }

    /// Checks that the types of the `schema_file` don't make the same name or header.
    ///
    /// # Note
    /// - A header is named by the snake case of its type, so `HTTPServer` and `HttpServer`
    ///   conflict.
    /// - A service also makes its dispatcher and its client. (ex: `GreeterService`)
    /// - A struct, a message or a variant also makes its forms. (ex: `PointRef`)
    /// - A builder is named even for a type that is its own builder, so a change doesn't rename.
    /// - A service can't be named like its context, which is a template parameter of its class.
    fn check_type_names(
        &self,
        errors: NameErrors<'_>,
        schema_file: &SchemaFile,
    ) -> Result<(), GenError> {
        let is_reserved = |type_dec: &&TypeDec| {
            matches!(type_dec, TypeDec::Service(_))
                && Self::LANGUAGE.type_name(*type_dec) == Self::CONTEXT
        };
        if let Some(type_dec) = schema_file.type_decs().iter().find(is_reserved) {
            return Err(errors.reserved_type(type_dec.type_name()));
        }
        errors.check_types(
            schema_file
                .type_decs()
                .iter()
                .flat_map(|type_dec: &TypeDec| {
                    self.type_dec_made_names(type_dec)
                        .into_iter()
                        .map(|name: String| (type_dec.type_name(), name))
                }),
        )
    }

    /// Checks that the members of the `type_dec` don't make the same name.
    ///
    /// # Note
    /// - A field is a member of the type and a getter of its ref, which can be escaped differently.
    /// - A case of a variant is a struct in it, so it can't have the name of the variant.
    /// - A case is a struct in the builder of the variant too, so it can't have its name either.
    /// - A case is in the names of the functions of the forms. (ex: `as_circle`)
    /// - A field is in the names of the setters of the forms. (ex: `set_names_at`)
    fn check_member_names(
        &self,
        errors: NameErrors<'_>,
        type_dec: &TypeDec,
    ) -> Result<(), GenError> {
        let type_name: TypeNameRef<'_> = type_dec.type_name();
        match type_dec {
            TypeDec::Struct(structure) => {
                let fields: Vec<(FieldNameRef<'_>, String)> = structure
                    .fields()
                    .iter()
                    .map(|field: &StructField| (field.field_name(), self.field_ident(field)))
                    .collect();
                self.check_field_names(errors, type_name, fields)?;
                self.check_setter_names(
                    errors,
                    type_name,
                    structure
                        .fields()
                        .iter()
                        .map(|field: &StructField| (field, field.base_type_tag())),
                )
            }
            TypeDec::Message(message) => {
                let fields: Vec<(FieldNameRef<'_>, String)> = message
                    .fields()
                    .iter()
                    .map(|field: &MessageField| {
                        (field.field_name(), self.message_field_ident(field))
                    })
                    .collect();
                self.check_field_names(errors, type_name, fields)?;
                self.check_setter_names(
                    errors,
                    type_name,
                    message
                        .fields()
                        .iter()
                        .map(|field: &MessageField| (field, field.type_tag())),
                )
            }
            TypeDec::Enum(enumeration) => errors.check_cases(
                type_name,
                enumeration
                    .cases()
                    .iter()
                    .map(|case: &EnumCase| (case.case_name(), self.case_ident(case))),
            ),
            TypeDec::Variant(variant) => {
                let cpp_name: &str = Self::LANGUAGE.type_name(variant);
                let builder: String = format!("{cpp_name}Builder");
                let is_reserved = |case: &&VariantCase| {
                    let ident: String = self.case_ident(*case);
                    ident == cpp_name || ident == builder
                };
                if let Some(case) = variant.cases().iter().find(is_reserved) {
                    return Err(errors.reserved_case(type_name, case.case_name()));
                }
                errors.check_cases(
                    type_name,
                    variant
                        .cases()
                        .iter()
                        .map(|case: &VariantCase| (case.case_name(), self.case_ident(case))),
                )?;
                errors.check_cases(
                    type_name,
                    variant.cases().iter().map(|case: &VariantCase| {
                        let name: &str = Self::LANGUAGE.case_name(case);
                        (case.case_name(), self.prefixed_ident("as", name))
                    }),
                )
            }
            TypeDec::Service(service) => errors.check_calls(
                type_name,
                service_names(
                    service,
                    |call: &ServiceCall| self.call_ident(call),
                    |sub_service: &SubService| self.call_ident(sub_service),
                ),
            ),
        }
    }

    /// Checks that the `fields` of the type with the `type_name` don't make the same name.
    ///
    /// # Note
    /// - Each of the `fields` is its name and its C++ identifier.
    /// - A field makes its identifier and the getter of its ref.
    fn check_field_names(
        &self,
        errors: NameErrors<'_>,
        type_name: TypeNameRef<'_>,
        fields: Vec<(FieldNameRef<'_>, String)>,
    ) -> Result<(), GenError> {
        let getters: Vec<(FieldNameRef<'_>, String)> = fields
            .iter()
            .map(|(name, ident): &(FieldNameRef<'_>, String)| (*name, self.getter_ident(ident)))
            .collect();
        errors.check_fields(type_name, fields)?;
        errors.check_fields(type_name, getters)
    }

    /// Checks that the setters of the `fields` of the type with the `type_name` don't make the same
    /// name.
    ///
    /// # Note
    /// - Each of the `fields` is a field and its type, without the option of a field of a struct.
    /// - A field makes its setter, and the setters of the elements of a collection.
    fn check_setter_names<'a, F, I>(
        &self,
        errors: NameErrors<'_>,
        type_name: TypeNameRef<'_>,
        fields: I,
    ) -> Result<(), GenError>
    where
        F: 'a + WithConfig + WithFieldName,
        I: IntoIterator<Item = (&'a F, &'a TypeTag)>,
    {
        let setters: Vec<(FieldNameRef<'a>, String)> = fields
            .into_iter()
            .flat_map(|(field, type_tag): (&'a F, &'a TypeTag)| {
                let name: &str = Self::LANGUAGE.field_name(field);
                let mut setters: Vec<String> = vec![self.prefixed_ident("set", name)];
                setters.extend(self.element_function_idents(name, type_tag));
                setters
                    .into_iter()
                    .map(move |setter: String| (field.field_name(), setter))
            })
            .collect();
        errors.check_fields(type_name, setters)
    }
}
