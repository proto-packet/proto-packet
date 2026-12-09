use crate::csharp::CSharpGenerator;
use crate::{GenError, NameErrors};
use proto_packet_tree::{
    EnumCase, MessageField, ServiceCall, StructField, TypeDec, TypeNameRef, VariantCase,
    WithCallName, WithCaseName, WithFieldName, WithTypeName,
};

impl CSharpGenerator {
    //! Check Member Names

    /// Checks that the members of the `type_dec` don't make the same property, case or method.
    ///
    /// # Note
    /// - An error has the names of the members in the schema.
    pub(crate) fn check_member_names(
        &self,
        errors: NameErrors<'_>,
        type_dec: &TypeDec,
    ) -> Result<(), GenError> {
        let type_name: TypeNameRef<'_> = type_dec.type_name();
        let type_ident: &str = self.type_ident(type_dec);
        match type_dec {
            TypeDec::Struct(structure) => errors.check_fields(
                type_name,
                structure.fields().iter().map(|field: &StructField| {
                    (
                        field.field_name(),
                        self.field_ident(field, type_ident, false),
                    )
                }),
            ),
            TypeDec::Message(message) => errors.check_fields(
                type_name,
                message.fields().iter().map(|field: &MessageField| {
                    (
                        field.field_name(),
                        self.field_ident(field, type_ident, true),
                    )
                }),
            ),
            TypeDec::Enum(enumeration) => errors.check_cases(
                type_name,
                enumeration.cases().iter().map(|case: &EnumCase| {
                    (case.case_name(), self.enum_case_ident(case).to_string())
                }),
            ),
            TypeDec::Variant(variant) => errors.check_cases(
                type_name,
                variant.cases().iter().map(|case: &VariantCase| {
                    (case.case_name(), self.case_class_ident(case, type_ident))
                }),
            ),
            TypeDec::Service(service) => {
                let interface_ident: String = self.interface_ident(type_ident);
                errors.check_calls(
                    type_name,
                    service.calls().iter().map(|call: &ServiceCall| {
                        (call.call_name(), self.call_ident(call, &interface_ident))
                    }),
                )
            }
        }
    }
}
