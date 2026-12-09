use crate::cpp::CppGenerator;
use crate::{GenError, NameErrors, snake_case};
use proto_packet_tree::{
    EnumCase, LinkedProject, MessageField, SchemaFile, ServiceCall, StructField, TypeDec,
    TypeNameRef, VariantCase, WithCallName, WithCaseName, WithFieldName, WithTypeName,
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
    /// - A service also makes its dispatcher. (ex: `GreeterService`)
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
                    let cpp_name: &str = Self::LANGUAGE.type_name(type_dec);
                    let mut names: Vec<String> = vec![
                        cpp_name.to_string(),
                        format!("{}.hpp", snake_case(cpp_name)),
                    ];
                    if matches!(type_dec, TypeDec::Service(_)) {
                        names.push(self.dispatcher_name(cpp_name));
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
    /// - A case of a variant is a struct in it, so it can't have the name of the variant.
    fn check_member_names(
        &self,
        errors: NameErrors<'_>,
        type_dec: &TypeDec,
    ) -> Result<(), GenError> {
        let type_name: TypeNameRef<'_> = type_dec.type_name();
        match type_dec {
            TypeDec::Struct(structure) => errors.check_fields(
                type_name,
                structure
                    .fields()
                    .iter()
                    .map(|field: &StructField| (field.field_name(), self.field_ident(field))),
            ),
            TypeDec::Message(message) => errors.check_fields(
                type_name,
                message.fields().iter().map(|field: &MessageField| {
                    (field.field_name(), self.message_field_ident(field))
                }),
            ),
            TypeDec::Enum(enumeration) => errors.check_cases(
                type_name,
                enumeration
                    .cases()
                    .iter()
                    .map(|case: &EnumCase| (case.case_name(), self.case_ident(case))),
            ),
            TypeDec::Variant(variant) => {
                let cpp_name: &str = Self::LANGUAGE.type_name(variant);
                let is_reserved = |case: &&VariantCase| self.case_ident(*case) == cpp_name;
                if let Some(case) = variant.cases().iter().find(is_reserved) {
                    return Err(errors.reserved_case(type_name, case.case_name()));
                }
                errors.check_cases(
                    type_name,
                    variant
                        .cases()
                        .iter()
                        .map(|case: &VariantCase| (case.case_name(), self.case_ident(case))),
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
}
