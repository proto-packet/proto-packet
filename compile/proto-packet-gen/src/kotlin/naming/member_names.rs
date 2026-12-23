use crate::jvm::{JvmContext, JvmGenerator};
use crate::kotlin::KotlinGenerator;
use crate::{GenError, NameErrors, camel_case, escape, upper_snake_case};
use proto_packet_tree::{
    CallNameRef, CaseNameRef, EnumCase, FieldNameRef, Message, MessageField, ModPath, Service,
    ServiceCall, Struct, StructField, TypeDec, TypeNameRef, TypeTag, VariantCase, WithCallName,
    WithCaseName, WithConfig, WithFieldName, WithTypeName, WithTypeTag,
};

/// A field of a struct or a message, with its name in Kotlin.
#[derive(Clone, Debug)]
pub(crate) struct KotlinField<'a> {
    /// The name in the schema, which JSON uses.
    pub(crate) schema_name: FieldNameRef<'a>,

    /// The name of the property.
    pub(crate) name: String,

    /// The type of a value, which is the base type of an optional struct field.
    pub(crate) type_tag: &'a TypeTag,

    /// Whether the field can be absent, like an optional struct field or a message field.
    pub(crate) is_optional: bool,

    /// The tag number of a message field.
    pub(crate) tag_number: Option<u16>,
}

impl KotlinGenerator {
    //! Constants

    /// The names of the functions of a generated struct or message that a property can't have.
    const FUNCTION_NAMES: &[&str] = &[
        "compareTo",
        "copy",
        "encode",
        "encodeTo",
        "equals",
        "hashCode",
        "toJson",
        "toString",
        "writeJson",
    ];

    /// The name of the property of the unknown fields of a message.
    pub(crate) const UNKNOWN_FIELDS: &str = "unknownFields";

    /// The name of the function that drops the unknown fields of a message.
    pub(crate) const DROP_UNKNOWN_FIELDS: &str = "dropUnknownFields";

    /// The name of the case of an enum or a variant that isn't known.
    pub(crate) const UNRECOGNIZED: &str = "Unrecognized";

    /// The name of the enum class of the known cases of an enum.
    pub(crate) const KNOWN: &str = "Known";

    /// The name of the private object of the codecs of the cases of a variant.
    pub(crate) const CODECS: &str = "Codecs";

    /// The name of a companion object, which a nested type can't have.
    pub(crate) const COMPANION: &str = "Companion";

    /// The name of the codec of a generated type.
    pub(crate) const CODEC_FIELD: &str = "CODEC";
}

impl KotlinGenerator {
    //! Type Names

    /// Gets the Kotlin name of the `type_dec`.
    pub(crate) fn type_name<T>(&self, type_dec: &T) -> String
    where
        T: WithConfig + WithTypeName,
    {
        self.ident(Self::LANGUAGE.type_name(type_dec))
    }
}

impl KotlinGenerator {
    //! Field Names

    /// Gets the fields of the `structure`, with their Kotlin names.
    pub(crate) fn struct_fields<'a>(
        &self,
        context: &JvmContext,
        mod_path: &ModPath,
        structure: &'a Struct,
    ) -> Result<Vec<KotlinField<'a>>, GenError> {
        let fields: Vec<KotlinField<'a>> = structure
            .fields()
            .iter()
            .map(|field: &'a StructField| {
                self.kotlin_field(field, field.base_type_tag(), field.is_optional(), None)
            })
            .collect();
        self.resolve_field_names(context, mod_path, structure.type_name(), fields, false)
    }

    /// Gets the fields of the `message`, with their Kotlin names.
    pub(crate) fn message_fields<'a>(
        &self,
        context: &JvmContext,
        mod_path: &ModPath,
        message: &'a Message,
    ) -> Result<Vec<KotlinField<'a>>, GenError> {
        let fields: Vec<KotlinField<'a>> = message
            .fields()
            .iter()
            .map(|field: &'a MessageField| {
                let tag_number: u16 = field.tag_number().get();
                self.kotlin_field(field, field.type_tag(), true, Some(tag_number))
            })
            .collect();
        self.resolve_field_names(context, mod_path, message.type_name(), fields, true)
    }

    /// Creates the Kotlin field of the `field`, with its camel case name.
    fn kotlin_field<'a, F>(
        &self,
        field: &'a F,
        type_tag: &'a TypeTag,
        is_optional: bool,
        tag_number: Option<u16>,
    ) -> KotlinField<'a>
    where
        F: WithConfig + WithFieldName,
    {
        KotlinField {
            schema_name: field.field_name(),
            name: camel_case(Self::LANGUAGE.field_name(field)),
            type_tag,
            is_optional,
            tag_number,
        }
    }

    /// Escapes the properties of the `fields` that would conflict, and checks the rest don't.
    ///
    /// # Note
    /// - A property named like a keyword, a function of the type or a package gets a trailing `_`.
    /// - Two fields with the same property or the same JVM getter conflict, which can't be escaped.
    fn resolve_field_names<'a>(
        &self,
        context: &JvmContext,
        mod_path: &ModPath,
        type_name: TypeNameRef<'_>,
        mut fields: Vec<KotlinField<'a>>,
        is_message: bool,
    ) -> Result<Vec<KotlinField<'a>>, GenError> {
        for field in &mut fields {
            let name: &str = field.name.as_str();
            let is_reserved: bool = self.is_keyword(name)
                || Self::FUNCTION_NAMES.contains(&name)
                || (is_message
                    && [Self::UNKNOWN_FIELDS, Self::DROP_UNKNOWN_FIELDS].contains(&name))
                || context.is_package_root(name);
            field.name = escape(name, is_reserved);
        }
        let names: Vec<(FieldNameRef<'a>, String)> = fields
            .iter()
            .flat_map(|field: &KotlinField<'a>| {
                let getter: String = self.jvm_getter(field.name.as_str());
                let mut names: Vec<String> = vec![field.name.clone()];
                if getter != field.name {
                    names.push(getter);
                }
                names
                    .into_iter()
                    .map(|name: String| (field.schema_name, name))
            })
            .collect();
        NameErrors::new(Self::LANGUAGE, mod_path).check_fields(type_name, names)?;
        Ok(fields)
    }
}

impl KotlinGenerator {
    //! Case Names

    /// Gets the names of the constants of the cases of an enum. (ex: `RED`)
    ///
    /// # Note
    /// - A constant named like the codec of the enum gets a trailing `_`.
    pub(crate) fn enum_case_names(
        &self,
        mod_path: &ModPath,
        type_dec: &TypeDec,
        cases: &[EnumCase],
    ) -> Result<Vec<String>, GenError> {
        let names: Vec<(CaseNameRef<'_>, String)> = cases
            .iter()
            .map(|case: &EnumCase| {
                let name: String =
                    self.ident(upper_snake_case(Self::LANGUAGE.case_name(case)).as_str());
                (
                    case.case_name(),
                    escape(name.as_str(), name == Self::CODEC_FIELD),
                )
            })
            .collect();
        self.check_case_names(mod_path, type_dec, names)
    }

    /// Gets the names of the classes of the cases of a variant. (ex: `Circle`)
    ///
    /// # Note
    /// - A class named like the variant or a nested type of it gets a trailing `_`.
    pub(crate) fn variant_case_names(
        &self,
        mod_path: &ModPath,
        type_dec: &TypeDec,
        cases: &[VariantCase],
    ) -> Result<Vec<String>, GenError> {
        let type_name: String = self.type_name(type_dec);
        let names: Vec<(CaseNameRef<'_>, String)> = cases
            .iter()
            .map(|case: &VariantCase| {
                let name: &str = Self::LANGUAGE.case_name(case);
                let is_reserved: bool = name == type_name
                    || [Self::UNRECOGNIZED, Self::CODECS, Self::COMPANION].contains(&name);
                (
                    case.case_name(),
                    escape(self.ident(name).as_str(), is_reserved),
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
        NameErrors::new(Self::LANGUAGE, mod_path)
            .check_cases(type_dec.type_name(), names.iter().cloned())?;
        Ok(names
            .into_iter()
            .map(|(_, name): (CaseNameRef<'_>, String)| name)
            .collect())
    }
}

impl KotlinGenerator {
    //! Call Names

    /// Gets the names of the functions of the calls of the `service`. (ex: `oldPing`)
    ///
    /// # Note
    /// - A function named like a keyword or a function of every JVM object gets a trailing `_`.
    pub(crate) fn call_names(
        &self,
        mod_path: &ModPath,
        service: &Service,
    ) -> Result<Vec<String>, GenError> {
        let names: Vec<(CallNameRef<'_>, String)> = service
            .calls()
            .iter()
            .map(|call: &ServiceCall| {
                let name: String = camel_case(Self::LANGUAGE.call_name(call));
                let is_reserved: bool = self.is_keyword(name.as_str())
                    || Self::OBJECT_FUNCTION_NAMES.contains(&name.as_str());
                (call.call_name(), escape(name.as_str(), is_reserved))
            })
            .collect();
        NameErrors::new(Self::LANGUAGE, mod_path)
            .check_calls(service.type_name(), names.iter().cloned())?;
        Ok(names
            .into_iter()
            .map(|(_, name): (CallNameRef<'_>, String)| name)
            .collect())
    }
}
