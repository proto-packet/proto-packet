use crate::jvm::{JvmContext, JvmField, JvmGenerator};
use crate::{
    GenError, NameErrors, camel_case, escape, pascal_case, service_names, upper_snake_case,
};
use proto_packet_tree::{
    CallNameRef, CaseNameRef, EnumCase, LinkedProject, Message, MessageField, ModPath, Service,
    ServiceCall, Struct, StructField, SubService, TypeDec, TypeNameRef, TypeTag, VariantCase,
    WithCallName, WithCaseName, WithConfig, WithFieldName, WithTypeName, WithTypeTag,
};

/// The names of the members of the types a JVM generator makes.
pub(crate) trait JvmNames: JvmGenerator {
    /// The name of the getter of the unknown fields of a message.
    const UNKNOWN_FIELDS: &'static str = "unknownFields";

    /// The name of the function that gets the value of a field of a message by its tag number.
    const GET_FIELD: &'static str = "getField";

    /// The name of the function that drops a field of a message by its tag number.
    const DROP_FIELD: &'static str = "dropField";

    /// The name of the function that drops the unknown fields of a message.
    const DROP_UNKNOWN_FIELDS: &'static str = "dropUnknownFields";

    /// The names of the members only a message has, which the getter of a field can't have.
    const MESSAGE_MEMBER_NAMES: &'static [&'static str] = &[
        Self::UNKNOWN_FIELDS,
        Self::GET_FIELD,
        Self::DROP_FIELD,
        Self::DROP_UNKNOWN_FIELDS,
    ];

    /// The name of the case of an enum or a variant that isn't known.
    const UNRECOGNIZED: &'static str = "Unrecognized";

    /// The name of the enum of the known cases of an enum.
    const KNOWN: &'static str = "Known";

    /// The name of the codec of a generated type.
    const CODEC_FIELD: &'static str = "CODEC";

    /// The name of the viewer of a generated ref.
    const VIEWER_FIELD: &'static str = "VIEWER";

    /// Checks if the `name` is a keyword.
    fn is_keyword(&self, name: &str) -> bool;

    /// Checks if the `type_dec` can't have the `name`, since a member of a generated type hides it.
    ///
    /// # Note
    /// - A constant of a type hides every type with its name.
    /// - A nested type can't have the name of the type it is in.
    fn is_hidden_type(&self, type_dec: &TypeDec, name: &str) -> bool {
        let is_nested: bool = match type_dec {
            TypeDec::Enum(_) => [Self::KNOWN, Self::UNRECOGNIZED].contains(&name),
            TypeDec::Variant(_) => name == Self::UNRECOGNIZED,
            TypeDec::Struct(_) | TypeDec::Message(_) | TypeDec::Service(_) => false,
        };
        is_nested || [Self::CODEC_FIELD, Self::VIEWER_FIELD].contains(&name)
    }

    /// Escapes the members of the `fields` that would conflict, and checks the rest don't.
    fn resolve_field_names<'a>(
        &self,
        context: &JvmContext,
        mod_path: &ModPath,
        type_name: TypeNameRef<'_>,
        fields: Vec<JvmField<'a>>,
        is_message: bool,
    ) -> Result<Vec<JvmField<'a>>, GenError>;

    /// Gets the names of the classes of the cases of a variant. (ex: `Circle`)
    ///
    /// # Note
    /// - A class named like the variant or a nested type of it gets a trailing `_`.
    fn variant_case_names(
        &self,
        mod_path: &ModPath,
        type_dec: &TypeDec,
        cases: &[VariantCase],
    ) -> Result<Vec<String>, GenError>;

    /// Checks that the types and members of the `project` get names that don't conflict.
    ///
    /// # Note
    /// - A service makes its interface, its class that is a runtime service and its client.
    fn check_names(&self, project: &LinkedProject) -> Result<(), GenError> {
        self.check_dependency_types(project)?;
        let context: JvmContext = JvmContext::new(self, project)?;
        for (mod_path, schema_file) in project.schema_files() {
            let type_decs: &[TypeDec] = schema_file.type_decs();
            let names: Vec<(&TypeDec, String)> = type_decs
                .iter()
                .flat_map(|type_dec: &TypeDec| {
                    self.type_dec_names(type_dec)
                        .into_iter()
                        .map(move |name: String| (type_dec, name))
                })
                .collect();
            let errors: NameErrors<'_> = NameErrors::new(self.language(), mod_path);
            errors.check_types(names.iter().map(|(type_dec, name): &(&TypeDec, String)| {
                (type_dec.type_name(), name.clone())
            }))?;
            errors.check_type_files(names.iter().map(
                |(type_dec, name): &(&TypeDec, String)| {
                    (type_dec.type_name(), self.type_file_name(name))
                },
            ))?;
            for type_dec in type_decs {
                self.check_member_names(&context, mod_path, type_dec)?;
            }
        }
        Ok(())
    }

    /// Checks that the members of the `type_dec` get names that don't conflict.
    fn check_member_names(
        &self,
        context: &JvmContext,
        mod_path: &ModPath,
        type_dec: &TypeDec,
    ) -> Result<(), GenError> {
        match type_dec {
            TypeDec::Struct(structure) => {
                self.struct_fields(context, mod_path, structure)?;
            }
            TypeDec::Message(message) => {
                self.message_fields(context, mod_path, message)?;
            }
            TypeDec::Enum(enumeration) => {
                self.enum_case_names(mod_path, type_dec, enumeration.cases())?;
            }
            TypeDec::Variant(variant) => {
                self.variant_case_names(mod_path, type_dec, variant.cases())?;
            }
            TypeDec::Service(service) => {
                self.call_names(mod_path, service)?;
            }
        }
        Ok(())
    }

    /// Gets the fields of the `structure`, with their names.
    fn struct_fields<'a>(
        &self,
        context: &JvmContext,
        mod_path: &ModPath,
        structure: &'a Struct,
    ) -> Result<Vec<JvmField<'a>>, GenError> {
        let fields: Vec<JvmField<'a>> = structure
            .fields()
            .iter()
            .map(|field: &'a StructField| {
                self.field(field, field.base_type_tag(), field.is_optional(), None)
            })
            .collect();
        self.resolve_field_names(context, mod_path, structure.type_name(), fields, false)
    }

    /// Gets the fields of the `message`, with their names.
    fn message_fields<'a>(
        &self,
        context: &JvmContext,
        mod_path: &ModPath,
        message: &'a Message,
    ) -> Result<Vec<JvmField<'a>>, GenError> {
        let fields: Vec<JvmField<'a>> = message
            .fields()
            .iter()
            .map(|field: &'a MessageField| {
                let tag_number: u16 = field.tag_number().get();
                self.field(field, field.type_tag(), true, Some(tag_number))
            })
            .collect();
        self.resolve_field_names(context, mod_path, message.type_name(), fields, true)
    }

    /// Creates the field of the `field`, with its camel case name.
    fn field<'a, F>(
        &self,
        field: &'a F,
        type_tag: &'a TypeTag,
        is_optional: bool,
        tag_number: Option<u16>,
    ) -> JvmField<'a>
    where
        F: WithConfig + WithFieldName,
    {
        let name: &str = self.language().field_name(field);
        JvmField {
            schema_name: field.field_name(),
            name: camel_case(name),
            upper: pascal_case(name),
            type_tag,
            is_optional,
            tag_number,
        }
    }

    /// Gets the names of the constants of the cases of an enum. (ex: `RED`)
    ///
    /// # Note
    /// - A constant named like the codec of the enum gets a trailing `_`.
    fn enum_case_names(
        &self,
        mod_path: &ModPath,
        type_dec: &TypeDec,
        cases: &[EnumCase],
    ) -> Result<Vec<String>, GenError> {
        let names: Vec<(CaseNameRef<'_>, String)> = cases
            .iter()
            .map(|case: &EnumCase| {
                let name: String =
                    self.escape_keyword(&upper_snake_case(self.language().case_name(case)));
                (
                    case.case_name(),
                    escape(name.as_str(), name == Self::CODEC_FIELD),
                )
            })
            .collect();
        self.check_case_names(mod_path, type_dec, names)
    }

    /// Checks that no two cases have the same `names`. Gets the names.
    fn check_case_names(
        &self,
        mod_path: &ModPath,
        type_dec: &TypeDec,
        names: Vec<(CaseNameRef<'_>, String)>,
    ) -> Result<Vec<String>, GenError> {
        NameErrors::new(self.language(), mod_path)
            .check_cases(type_dec.type_name(), names.iter().cloned())?;
        Ok(names
            .into_iter()
            .map(|(_, name): (CaseNameRef<'_>, String)| name)
            .collect())
    }

    /// Gets the names of the functions of the calls of the `service`. (ex: `oldPing`)
    ///
    /// # Note
    /// - The client has a function for each sub-service too, so no two can have the same name.
    /// - The function of a client that doesn't block has a name of its own. (ex: `oldPingAsync`)
    fn call_names(&self, mod_path: &ModPath, service: &Service) -> Result<Vec<String>, GenError> {
        let mut names: Vec<(CallNameRef<'_>, String)> = service_names(
            service,
            |call: &ServiceCall| self.call_name(call),
            |sub_service: &SubService| self.call_name(sub_service),
        );
        names.extend(service.calls().iter().filter_map(|call: &ServiceCall| {
            Some((call.call_name(), self.client_async_call_name(call)?))
        }));
        NameErrors::new(self.language(), mod_path).check_calls(service.type_name(), names)?;
        Ok(service
            .calls()
            .iter()
            .map(|call: &ServiceCall| self.call_name(call))
            .collect())
    }

    /// Gets the name of the function of a client that makes the `call` without blocking, if the
    /// clients of the language have one.
    fn client_async_call_name(&self, call: &ServiceCall) -> Option<String> {
        self.async_call_name(camel_case(self.language().call_name(call)).as_str())
    }

    /// Gets the name of the function of the `call` or the sub-service.
    ///
    /// # Note
    /// - A function named like a keyword or a function of every JVM object gets a trailing `_`.
    fn call_name<C>(&self, call: &C) -> String
    where
        C: WithCallName + WithConfig,
    {
        let name: String = camel_case(self.language().call_name(call));
        let is_reserved: bool =
            self.is_keyword(name.as_str()) || Self::OBJECT_FUNCTION_NAMES.contains(&name.as_str());
        escape(name.as_str(), is_reserved)
    }
}
