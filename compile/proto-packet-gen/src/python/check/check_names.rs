use crate::python::PythonGenerator;
use crate::{GenError, NameErrors, service_names};
use proto_packet_tree::{
    DependencyFile, EnumCase, FieldNameRef, LinkedProject, MessageField, ModNameRef, ModPath,
    QualifiedName, SchemaFile, ServiceCall, StructField, SubService, TypeDec, TypeNameRef, TypeTag,
    VariantCase, WithCaseName, WithConfig, WithFieldName, WithTypeName, WithTypeTag,
};
use std::collections::BTreeMap;

impl PythonGenerator {
    //! Check Names

    /// Checks that the names of the linked `project` don't conflict in the generated code.
    ///
    /// # Note
    /// - A name that is a keyword, or that a generated member has, gets a trailing `_`.
    /// - So only two names that make the same name conflict, such as by a `python.name`.
    pub(crate) fn check_names(&self, project: &LinkedProject) -> Result<(), GenError> {
        self.check_dependencies(project)?;
        for (mod_path, schema_file) in project.schema_files() {
            let errors: NameErrors<'_> = NameErrors::new(Self::LANGUAGE, mod_path);
            for type_dec in schema_file.type_decs() {
                self.check_member_names(errors, type_dec)?;
            }
            self.check_class_names(errors, schema_file)?;
        }
        Ok(())
    }

    /// Checks that each direct dependency has a Python package and no type conflicts with it.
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
            let module: String = self.dependency_module_name(project, mod_path)?;
            for type_dec in file.schema_file().type_decs() {
                let qualified: QualifiedName =
                    QualifiedName::from_parts(mod_path.to_ref(), type_dec.type_name());
                for class in self.class_names(type_dec) {
                    dependency_types.insert(format!("{module}.{class}"), qualified.clone());
                }
            }
        }
        for (mod_path, schema_file) in project.schema_files() {
            let module: String = format!(
                "{root}.{}",
                self.mod_file_names(mod_path.to_ref()).join(".")
            );
            for type_dec in schema_file.type_decs() {
                for class in self.class_names(type_dec) {
                    let full_name: String = format!("{module}.{class}");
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

    /// Gets the Python root package of the dependency mounted on `mount`.
    pub(crate) fn dependency_package<'a>(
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

    /// Gets the dotted Python module path of a direct dependency schema file with `mod_path`.
    fn dependency_module_name(
        &self,
        project: &LinkedProject,
        mod_path: &ModPath,
    ) -> Result<String, GenError> {
        let mut mod_names = mod_path.mod_names();
        let mount: ModNameRef<'_> = mod_names
            .next()
            .expect("the schema file of a dependency is in the mod it is mounted on");
        let root: &str = self.dependency_package(project, mount)?;
        let parts: Vec<String> = mod_names
            .map(|name: ModNameRef<'_>| self.mod_file_name(name))
            .collect();
        Ok(format!("{root}.{}", parts.join(".")))
    }

    /// Checks that the members of the `type_dec` don't make the same attribute or member.
    ///
    /// # Note
    /// - A field makes its attribute and the setters of its elements. (ex: `set_names_at`)
    fn check_member_names(
        &self,
        errors: NameErrors<'_>,
        type_dec: &TypeDec,
    ) -> Result<(), GenError> {
        let type_name: TypeNameRef<'_> = type_dec.type_name();
        match type_dec {
            TypeDec::Struct(structure) => errors.check_fields(
                type_name,
                structure.fields().iter().flat_map(|field: &StructField| {
                    self.field_names(field, field.base_type_tag(), false)
                }),
            ),
            TypeDec::Message(message) => errors.check_fields(
                type_name,
                message.fields().iter().flat_map(|field: &MessageField| {
                    self.field_names(field, field.type_tag(), true)
                }),
            ),
            TypeDec::Enum(enumeration) => errors.check_cases(
                type_name,
                enumeration
                    .cases()
                    .iter()
                    .map(|case: &EnumCase| (case.case_name(), self.enum_member_name(case))),
            ),
            TypeDec::Variant(variant) => errors.check_cases(
                type_name,
                variant.cases().iter().flat_map(|case: &VariantCase| {
                    [
                        (case.case_name(), self.case_class_name(variant, case)),
                        (case.case_name(), self.case_method(case, "set_")),
                    ]
                }),
            ),
            TypeDec::Service(service) => errors.check_calls(
                type_name,
                service_names(
                    service,
                    |call: &ServiceCall| self.call_method(call),
                    |sub_service: &SubService| self.sub_service_property(sub_service),
                ),
            ),
        }
    }

    /// Gets the names the `field` of the `type_tag` makes, of a message with `is_message`.
    fn field_names<'a, F>(
        &self,
        field: &'a F,
        type_tag: &TypeTag,
        is_message: bool,
    ) -> Vec<(FieldNameRef<'a>, String)>
    where
        F: WithConfig + WithFieldName,
    {
        let mut names: Vec<String> = vec![self.field_attr(field, is_message)];
        names.extend(self.element_setter_names(field, type_tag));
        names
            .into_iter()
            .map(|name: String| (field.field_name(), name))
            .collect()
    }

    /// Checks that the types of the `schema_file` don't make the same class.
    ///
    /// # Note
    /// - The members are checked first, so no two cases of a variant make the same class.
    fn check_class_names(
        &self,
        errors: NameErrors<'_>,
        schema_file: &SchemaFile,
    ) -> Result<(), GenError> {
        errors.check_types(
            schema_file
                .type_decs()
                .iter()
                .flat_map(|type_dec: &TypeDec| {
                    self.class_names(type_dec)
                        .into_iter()
                        .map(|class: String| (type_dec.type_name(), class))
                }),
        )
    }

    /// Gets the classes the `type_dec` makes.
    ///
    /// # Note
    /// - A struct, a message and a variant make the classes of their forms. (ex: `PointRef`)
    /// - A variant makes a class for each of its cases, and one for its unrecognized case.
    /// - A service makes its class, the class of its wrapper and the class of its client.
    /// - The client is reserved even without calls, so adding a call doesn't make a conflict.
    fn class_names(&self, type_dec: &TypeDec) -> Vec<String> {
        let class: String = self.class_name(type_dec);
        let forms = |forms: &[&str]| -> Vec<String> {
            let mut classes: Vec<String> = vec![class.clone()];
            classes.extend(forms.iter().map(|form: &&str| format!("{class}{form}")));
            classes
        };
        match type_dec {
            TypeDec::Struct(_) => forms(Self::STRUCT_FORMS),
            TypeDec::Message(_) => forms(Self::FORMS),
            TypeDec::Enum(_) => vec![class.clone()],
            TypeDec::Variant(variant) => {
                let mut classes: Vec<String> = forms(Self::FORMS);
                classes.push(self.unrecognized_class_name(variant));
                for case in variant.cases() {
                    classes.push(self.case_class_name(variant, case));
                }
                classes
            }
            TypeDec::Service(service) => {
                vec![
                    self.class_name(service),
                    self.service_wrapper_name(service),
                    self.service_client_name(service),
                ]
            }
        }
    }
}
