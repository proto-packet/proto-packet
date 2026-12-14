use crate::cpp::CppGenerator;
use crate::{GenError, NameErrors, snake_case};
use proto_packet_tree::{
    EnumCase, FieldNameRef, LinkedProject, MessageField, SchemaFile, ServiceCall, StructField,
    TypeDec, TypeNameRef, TypeTag, VariantCase, WithCallName, WithCaseName, WithConfig,
    WithFieldName, WithTypeName, WithTypeTag,
};

impl CppGenerator {
    //! Check Names

    /// Checks that the names of the `project` don't conflict in C++.
    pub(crate) fn check_names(&self, project: &LinkedProject) -> Result<(), GenError> {
        for (mod_path, schema_file) in project.schema_files() {
            let errors: NameErrors<'_> = NameErrors::new(Self::LANGUAGE, mod_path);
            self.check_type_names(errors, schema_file)?;
            for type_dec in schema_file.type_decs() {
                self.check_member_names(errors, type_dec)?;
            }
        }
        Ok(())
    }

    /// Checks that the types of the `schema_file` don't make the same name or header.
    ///
    /// # Note
    /// - A header is named by the snake case of its type, so `HTTPServer` & `HttpServer` conflict.
    /// - A service also makes its dispatcher & its client. (ex: `GreeterService`)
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
                    let cpp_name: &str = Self::LANGUAGE.type_name(type_dec);
                    let mut names: Vec<String> = vec![
                        cpp_name.to_string(),
                        format!("{}.hpp", snake_case(cpp_name)),
                    ];
                    let forms: &[&str] = match type_dec {
                        TypeDec::Struct(_) => &["Ref", "Mut", "Buf", "View", "ViewMut", "Builder"],
                        TypeDec::Message(_) | TypeDec::Variant(_) => {
                            &["Ref", "Buf", "View", "Builder"]
                        }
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
                        .into_iter()
                        .map(|name: String| (type_dec.type_name(), name))
                }),
        )
    }

    /// Checks that the members of the `type_dec` don't make the same name.
    ///
    /// # Note
    /// - A field is a member of the type & a getter of its ref, which can be escaped differently.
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
                service
                    .calls()
                    .iter()
                    .map(|call: &ServiceCall| (call.call_name(), self.call_ident(call))),
            ),
        }
    }

    /// Checks that the `fields` of the type with the `type_name` don't make the same name.
    ///
    /// # Note
    /// - Each of the `fields` is its name & its C++ identifier.
    /// - A field makes its identifier & the getter of its ref.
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
    /// - Each of the `fields` is a field & its type, without the option of a field of a struct.
    /// - A field makes its setter, & the setters of the elements of a collection.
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
