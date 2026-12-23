use crate::go::{GoFile, GoGenerator, GoNames};
use crate::{GenError, NameErrors, service_names};
use proto_packet_tree::{
    CaseNameRef, DependencyFile, EnumCase, FieldNameRef, LinkedProject, MessageField, ModNameRef,
    ModPath, QualifiedName, SchemaFile, ServiceCall, StructField, SubService, TypeDec, TypeNameRef,
    TypeTag, VariantCase, WithCaseName, WithFieldName, WithTypeName, WithTypeTag,
};
use std::collections::BTreeMap;

/// A name a type makes in its package, with the case that makes it if a case does.
type MadeName<'a> = (TypeNameRef<'a>, Option<CaseNameRef<'a>>);

impl GoGenerator {
    //! Check Names

    /// Checks that the names of the linked `project` don't conflict in the generated code.
    ///
    /// # Note
    /// - A name that only conflicts with a method or a variable of the generated code is renamed.
    pub(crate) fn check_names(&self, project: &LinkedProject) -> Result<(), GenError> {
        self.check_dependencies(project)?;
        for (mod_path, schema_file) in project.schema_files() {
            let errors: NameErrors<'_> = NameErrors::new(Self::LANGUAGE, mod_path);
            for type_dec in schema_file.type_decs() {
                Self::check_member_names(errors, type_dec)?;
            }
            Self::check_package_names(errors, schema_file)?;
        }
        Ok(())
    }

    /// Checks that each direct dependency has a Go package and no type conflicts with it.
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
            let import_path: String = self.dependency_import_path(project, mod_path)?;
            for type_dec in file.schema_file().type_decs() {
                let qualified: QualifiedName =
                    QualifiedName::from_parts(mod_path.to_ref(), type_dec.type_name());
                for (_, name) in Self::package_names(type_dec) {
                    dependency_types.insert(format!("{import_path}.{name}"), qualified.clone());
                }
            }
        }
        let root: &str = self.package().unwrap_or_default().trim_end_matches('/');
        for (mod_path, schema_file) in project.schema_files() {
            let folders: String = GoNames.package_folders(mod_path.to_ref()).join("/");
            let import_path: String = if root.is_empty() {
                folders
            } else {
                format!("{root}/{folders}")
            };
            for type_dec in schema_file.type_decs() {
                for (_, name) in Self::package_names(type_dec) {
                    let full_name: String = format!("{import_path}.{name}");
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

    /// Gets the Go import path of the dependency mounted on `mount`.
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

    /// Gets the Go import path of a direct dependency's schema file with the mounted `mod_path`.
    fn dependency_import_path(
        &self,
        project: &LinkedProject,
        mod_path: &ModPath,
    ) -> Result<String, GenError> {
        let mut mod_names = mod_path.mod_names();
        let mount: ModNameRef<'_> = mod_names
            .next()
            .expect("the schema file of a dependency is in the mod it is mounted on");
        let root: &str = self
            .dependency_package(project, mount)?
            .trim_end_matches('/');
        let folders: String = mod_names
            .map(|name: ModNameRef<'_>| GoNames.package_name(name))
            .collect::<Vec<String>>()
            .join("/");
        Ok(format!("{root}/{folders}"))
    }

    /// Checks that the fields, the cases or the calls of the `type_dec` don't make the same name.
    ///
    /// # Note
    /// - No two fields of a struct or a message make the same setter of a buf either.
    fn check_member_names(errors: NameErrors<'_>, type_dec: &TypeDec) -> Result<(), GenError> {
        let type_name: TypeNameRef<'_> = type_dec.type_name();
        match type_dec {
            TypeDec::Struct(structure) => {
                errors.check_fields(
                    type_name,
                    structure.fields().iter().map(|field: &StructField| {
                        (field.field_name(), GoNames.struct_field_name(field))
                    }),
                )?;
                errors.check_fields(
                    type_name,
                    structure.fields().iter().flat_map(|field: &StructField| {
                        let name: String = GoNames.struct_field_name(field);
                        Self::setter_names(field, name.as_str(), field.base_type_tag())
                    }),
                )
            }
            TypeDec::Message(message) => {
                errors.check_fields(
                    type_name,
                    message.fields().iter().map(|field: &MessageField| {
                        (field.field_name(), GoNames.message_field_name(field))
                    }),
                )?;
                errors.check_fields(
                    type_name,
                    message.fields().iter().flat_map(|field: &MessageField| {
                        let name: String = GoNames.message_field_name(field);
                        Self::setter_names(field, name.as_str(), field.type_tag())
                    }),
                )
            }
            TypeDec::Enum(enumeration) => errors.check_cases(
                type_name,
                enumeration
                    .cases()
                    .iter()
                    .map(|case: &EnumCase| (case.case_name(), GoNames.case_name(case))),
            ),
            TypeDec::Variant(variant) => {
                let go_name: String = GoNames.type_name(variant);
                errors.check_cases(
                    type_name,
                    variant.cases().iter().map(|case: &VariantCase| {
                        let case_type: String = GoFile::case_type_name(go_name.as_str(), case);
                        (case.case_name(), case_type)
                    }),
                )
            }
            TypeDec::Service(service) => errors.check_calls(
                type_name,
                service_names(
                    service,
                    |call: &ServiceCall| GoNames.call_name(call),
                    |sub_service: &SubService| GoNames.call_name(sub_service),
                ),
            ),
        }
    }

    /// Gets the setters of a buf that the `field` with the Go `name` and the `type_tag` makes.
    ///
    /// # Note
    /// - A setter of a field can be named like an element setter of another. (ex: `SetXAt`)
    fn setter_names<'a, F>(
        field: &'a F,
        name: &str,
        type_tag: &TypeTag,
    ) -> Vec<(FieldNameRef<'a>, String)>
    where
        F: WithFieldName,
    {
        GoNames
            .setter_names(name, type_tag)
            .into_iter()
            .map(|setter: String| (field.field_name(), setter))
            .collect()
    }

    /// Checks that the types of the `schema_file` don't make the same name in its package.
    ///
    /// # Note
    /// - A case that makes the name of a fn or a type of its own enum or variant is reserved.
    /// - The forms of a type are named after it. (ex: `PointRef` and `PointBuf` for `Point`)
    /// - A service reserves the names of its client, even without calls.
    fn check_package_names(
        errors: NameErrors<'_>,
        schema_file: &SchemaFile,
    ) -> Result<(), GenError> {
        let names: Vec<(MadeName<'_>, String)> = schema_file
            .type_decs()
            .iter()
            .flat_map(Self::package_names)
            .collect();
        match NameErrors::find_conflict(names) {
            Some((first, second, _)) if first.0 == second.0 => {
                let case_name: Option<CaseNameRef<'_>> = second.1.or(first.1);
                let case_name: CaseNameRef<'_> = case_name.expect("a type makes unique names");
                Err(errors.reserved_case(second.0, case_name))
            }
            Some((first, second, name)) => Err(errors.type_conflict(first.0, second.0, name)),
            None => Ok(()),
        }
    }

    /// Gets the names the `type_dec` makes in its package, with the type and the case that make
    /// them.
    fn package_names(type_dec: &TypeDec) -> Vec<(MadeName<'_>, String)> {
        let type_name: TypeNameRef<'_> = type_dec.type_name();
        let name: String = GoNames.type_name(type_dec);
        let mut names: Vec<(MadeName<'_>, String)> = Vec::default();
        match type_dec {
            TypeDec::Struct(_) | TypeDec::Message(_) => {
                let is_struct: bool = matches!(type_dec, TypeDec::Struct(_));
                names.push(((type_name, None), GoNames.layout_name(name.as_str())));
                for made in GoNames.form_names(name.as_str(), is_struct) {
                    names.push(((type_name, None), made));
                }
                names.push(((type_name, None), name));
            }
            TypeDec::Enum(enumeration) => {
                names.push(((type_name, None), GoNames.layout_name(name.as_str())));
                names.push(((type_name, None), format!("Parse{name}")));
                for case in enumeration.cases() {
                    let case_name: String = GoNames.case_name(case);
                    names.push((
                        (type_name, Some(case.case_name())),
                        format!("{name}{case_name}"),
                    ));
                }
                names.push(((type_name, None), name));
            }
            TypeDec::Variant(variant) => {
                names.push(((type_name, None), GoNames.layout_name(name.as_str())));
                for made in [
                    format!("{name}{}", GoNames::UNRECOGNIZED),
                    format!("Unmarshal{name}"),
                    format!("Unmarshal{name}JSON"),
                    format!("Decode{name}Packet"),
                    format!("Decode{name}JSON"),
                    format!("decode{name}Case"),
                ] {
                    names.push(((type_name, None), made));
                }
                for made in GoNames.form_names(name.as_str(), false) {
                    names.push(((type_name, None), made));
                }
                for case in variant.cases() {
                    let case_type: String = GoFile::case_type_name(name.as_str(), case);
                    if case.type_tag().is_some() {
                        let builder: String = GoNames.builder_name(case_type.as_str());
                        names.push(((type_name, Some(case.case_name())), builder));
                    }
                    names.push(((type_name, Some(case.case_name())), case_type));
                }
                names.push(((type_name, None), name));
            }
            TypeDec::Service(_) => {
                for made in [
                    GoNames.service_wrapper_name(name.as_str()),
                    GoNames.service_constructor_name(name.as_str()),
                    GoNames.service_client_name(name.as_str()),
                    GoNames.service_client_constructor_name(name.as_str()),
                ] {
                    names.push(((type_name, None), made));
                }
                names.push(((type_name, None), name));
            }
        }
        names
    }
}
