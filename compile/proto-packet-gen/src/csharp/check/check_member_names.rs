use crate::csharp::CSharpGenerator;
use crate::{GenError, NameErrors, service_names};
use proto_packet_tree::{
    CaseNameRef, EnumCase, FieldNameRef, MessageField, ServiceCall, StructField, SubService,
    TypeDec, TypeNameRef, VariantCase, WithCaseName, WithFieldName, WithTypeName,
};

impl CSharpGenerator {
    //! Check Member Names

    /// Checks that the members of the `type_dec` don't make the same property, case or method.
    ///
    /// # Note
    /// - An error has the names of the members in the schema.
    /// - The properties of the forms, and the case classes of a builder, are checked too.
    pub(crate) fn check_member_names(
        &self,
        errors: NameErrors<'_>,
        type_dec: &TypeDec,
    ) -> Result<(), GenError> {
        let type_name: TypeNameRef<'_> = type_dec.type_name();
        let type_ident: &str = self.type_ident(type_dec);
        match type_dec {
            TypeDec::Struct(structure) => {
                let idents: Vec<(FieldNameRef<'_>, String)> = structure
                    .fields()
                    .iter()
                    .map(|field: &StructField| {
                        (
                            field.field_name(),
                            self.field_ident(field, type_ident, false),
                        )
                    })
                    .collect();
                self.check_field_idents(errors, type_name, type_ident, idents)
            }
            TypeDec::Message(message) => {
                let idents: Vec<(FieldNameRef<'_>, String)> = message
                    .fields()
                    .iter()
                    .map(|field: &MessageField| {
                        (
                            field.field_name(),
                            self.field_ident(field, type_ident, true),
                        )
                    })
                    .collect();
                self.check_field_idents(errors, type_name, type_ident, idents)
            }
            TypeDec::Enum(enumeration) => errors.check_cases(
                type_name,
                enumeration.cases().iter().map(|case: &EnumCase| {
                    (case.case_name(), self.enum_case_ident(case).to_string())
                }),
            ),
            TypeDec::Variant(variant) => {
                let idents: Vec<(CaseNameRef<'_>, String)> = variant
                    .cases()
                    .iter()
                    .map(|case: &VariantCase| {
                        (case.case_name(), self.case_class_ident(case, type_ident))
                    })
                    .collect();
                errors.check_cases(type_name, idents.iter().cloned())?;
                errors.check_cases(
                    type_name,
                    idents.into_iter().map(|(name, ident)| {
                        (name, self.builder_case_ident(ident.as_str(), type_ident))
                    }),
                )
            }
            TypeDec::Service(service) => {
                let interface_ident: String = self.interface_ident(type_ident);
                let client_ident: String = self.client_ident(type_ident);
                errors.check_calls(
                    type_name,
                    service_names(
                        service,
                        |call: &ServiceCall| self.call_ident(call, &interface_ident),
                        |sub_service: &SubService| {
                            self.sub_service_ident(sub_service, &client_ident)
                        },
                    ),
                )
            }
        }
    }

    /// Checks that the fields of the type with the C# `type_ident` and the `idents` of their
    /// properties don't make the same property, natively or in the forms.
    fn check_field_idents(
        &self,
        errors: NameErrors<'_>,
        type_name: TypeNameRef<'_>,
        type_ident: &str,
        idents: Vec<(FieldNameRef<'_>, String)>,
    ) -> Result<(), GenError> {
        errors.check_fields(type_name, idents.iter().cloned())?;
        errors.check_fields(
            type_name,
            idents
                .into_iter()
                .map(|(name, ident)| (name, self.form_field_ident(ident.as_str(), type_ident))),
        )
    }
}
