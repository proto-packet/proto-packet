use crate::java::{JavaGenerator, Primitive};
use crate::jvm::{JvmContext, JvmGenerator};
use crate::{ESCAPE, GenError, NameErrors, camel_case, escape, pascal_case, upper_snake_case};
use proto_packet_tree::{
    CallNameRef, CaseNameRef, EnumCase, FieldNameRef, Message, MessageField, ModPath, Service,
    ServiceCall, Struct, StructField, TypeDec, TypeNameRef, TypeTag, VariantCase, WithCallName,
    WithCaseName, WithConfig, WithFieldName, WithTypeName, WithTypeTag,
};

/// A field of a struct or a message, with its names in Java.
#[derive(Clone, Debug)]
pub(crate) struct JavaField<'a> {
    /// The name in the schema, which JSON uses.
    pub(crate) schema_name: FieldNameRef<'a>,

    /// The name of the getter and of the stored field.
    pub(crate) name: String,

    /// The name with its first letter uppercase, for the names of its other functions.
    pub(crate) upper: String,

    /// The type of a value, which is the base type of an optional struct field.
    pub(crate) type_tag: &'a TypeTag,

    /// Whether the field can be absent, like an optional struct field or a message field.
    pub(crate) is_optional: bool,

    /// The tag number of a message field.
    pub(crate) tag_number: Option<u16>,
}

impl JavaField<'_> {
    //! Properties

    /// Gets the primitive the value is stored as.
    pub(crate) fn primitive(&self) -> Option<Primitive> {
        Primitive::of(self.type_tag)
    }

    /// Gets the name of the boolean that tells if a primitive value is present.
    pub(crate) fn has(&self) -> String {
        format!("has{}", self.upper)
    }

    /// Gets the name of the function with the `prefix`. (ex: `setName`)
    pub(crate) fn function(&self, prefix: &str) -> String {
        format!("{prefix}{}", self.upper)
    }

    /// Gets the name of the getter of the stored number of a time. (ex: `createdNanos`)
    pub(crate) fn raw_getter(&self) -> Option<String> {
        let unit: &str = self.primitive()?.time_unit()?;
        Some(format!("{}{unit}", self.camel()))
    }

    /// Gets the name of the getter of a value or its default, for an optional number.
    pub(crate) fn or_default(&self) -> Option<String> {
        let primitive: Primitive = self.primitive()?;
        if self.is_optional && !primitive.is_time() {
            Some(format!("{}OrDefault", self.camel()))
        } else {
            None
        }
    }

    /// Gets the camel case name, without the `_` that keeps it from a conflict.
    pub(crate) fn camel(&self) -> &str {
        self.name.strip_suffix(ESCAPE).unwrap_or(self.name.as_str())
    }

    /// Gets the names of the functions it makes, other than its getter.
    pub(crate) fn functions(&self) -> Vec<String> {
        let mut functions: Vec<String> = vec![self.function("set"), self.function("with")];
        if self.is_optional {
            functions.push(self.has());
            functions.push(self.function("clear"));
            functions.push(self.function("without"));
        }
        functions.extend(self.raw_getter());
        functions.extend(self.or_default());
        functions.extend(self.element_functions());
        functions
    }
}

impl JavaField<'_> {
    //! Element Functions

    /// Gets the name of the setter of an element of a list or an array. (ex: `setNamesAt`)
    pub(crate) fn at_setter(&self) -> String {
        format!("set{}At", self.upper)
    }

    /// Gets the name of the adder of an element of a set. (ex: `addNamesElement`)
    pub(crate) fn element_adder(&self) -> String {
        format!("add{}Element", self.upper)
    }

    /// Gets the name of the remover of an element of a set. (ex: `removeNamesElement`)
    pub(crate) fn element_remover(&self) -> String {
        format!("remove{}Element", self.upper)
    }

    /// Gets the name of the setter of an entry of a map. (ex: `setScoresEntry`)
    pub(crate) fn entry_setter(&self) -> String {
        format!("set{}Entry", self.upper)
    }

    /// Gets the name of the remover of an entry of a map. (ex: `removeScoresEntry`)
    pub(crate) fn entry_remover(&self) -> String {
        format!("remove{}Entry", self.upper)
    }

    /// Gets the names of the functions that change one element of a list, an array, a set or a map.
    pub(crate) fn element_functions(&self) -> Vec<String> {
        match self.type_tag {
            TypeTag::List { .. } | TypeTag::Array { .. } => vec![self.at_setter()],
            TypeTag::Set { .. } => vec![self.element_adder(), self.element_remover()],
            TypeTag::Map { .. } => vec![self.entry_setter(), self.entry_remover()],
            _ => Vec::default(),
        }
    }
}

impl JavaGenerator {
    //! Constants

    /// The names of the functions of a struct or a message and its forms, which a getter can't
    /// have.
    const FUNCTION_NAMES: &[&str] = &[
        "clone",
        "compareTo",
        "asRef",
        "decode",
        "encode",
        "encodeTo",
        "encodedLength",
        "equals",
        "finalize",
        "fromJson",
        "getClass",
        "hashCode",
        "notify",
        "notifyAll",
        "readJson",
        "toBuf",
        "toJson",
        "toString",
        "wait",
        "writeJson",
    ];

    /// The name of the getter of the unknown fields of a message.
    pub(crate) const UNKNOWN_FIELDS: &str = "unknownFields";

    /// The name of the function that drops the unknown fields of a message.
    pub(crate) const DROP_UNKNOWN_FIELDS: &str = "dropUnknownFields";

    /// The name of the case of an enum or a variant that isn't known.
    pub(crate) const UNRECOGNIZED: &str = "Unrecognized";

    /// The name of the enum of the known cases of an enum.
    pub(crate) const KNOWN: &str = "Known";

    /// The name of the codec of a generated type, and of its nested class.
    pub(crate) const CODEC_FIELD: &str = "CODEC";

    /// The name of the nested class of the codec of a generated type.
    pub(crate) const CODEC_CLASS: &str = "Codec";
}

impl JavaGenerator {
    //! Type Names

    /// Gets the Java name of the `type_dec`.
    ///
    /// # Note
    /// - A type with the name of a `java.lang` type the generated code uses gets a trailing `_`.
    pub(crate) fn type_name<T>(&self, type_dec: &T) -> String
    where
        T: WithConfig + WithTypeName,
    {
        let name: &str = Self::LANGUAGE.type_name(type_dec);
        escape(name, self.is_java_lang_type(name) || self.is_keyword(name))
    }
}

impl JavaGenerator {
    //! Field Names

    /// Gets the fields of the `structure`, with their Java names.
    pub(crate) fn struct_fields<'a>(
        &self,
        context: &JvmContext,
        mod_path: &ModPath,
        structure: &'a Struct,
    ) -> Result<Vec<JavaField<'a>>, GenError> {
        let fields: Vec<JavaField<'a>> = structure
            .fields()
            .iter()
            .map(|field: &'a StructField| {
                self.java_field(field, field.base_type_tag(), field.is_optional(), None)
            })
            .collect();
        self.resolve_field_names(context, mod_path, structure.type_name(), fields, false)
    }

    /// Gets the fields of the `message`, with their Java names.
    pub(crate) fn message_fields<'a>(
        &self,
        context: &JvmContext,
        mod_path: &ModPath,
        message: &'a Message,
    ) -> Result<Vec<JavaField<'a>>, GenError> {
        let fields: Vec<JavaField<'a>> = message
            .fields()
            .iter()
            .map(|field: &'a MessageField| {
                let tag_number: u16 = field.tag_number().get();
                self.java_field(field, field.type_tag(), true, Some(tag_number))
            })
            .collect();
        self.resolve_field_names(context, mod_path, message.type_name(), fields, true)
    }

    /// Creates the Java field of the `field`, with its camel case name.
    fn java_field<'a, F>(
        &self,
        field: &'a F,
        type_tag: &'a TypeTag,
        is_optional: bool,
        tag_number: Option<u16>,
    ) -> JavaField<'a>
    where
        F: WithConfig + WithFieldName,
    {
        let name: &str = Self::LANGUAGE.field_name(field);
        JavaField {
            schema_name: field.field_name(),
            name: camel_case(name),
            upper: pascal_case(name),
            type_tag,
            is_optional,
            tag_number,
        }
    }

    /// Escapes the getters of the `fields` that would conflict, and checks the rest don't.
    ///
    /// # Note
    /// - A getter named like a keyword, a function of the type or a package gets a trailing `_`.
    /// - So does a getter named like a function of another field. (ex: `hasName`)
    /// - Two fields that make the same function conflict, which can't be escaped.
    fn resolve_field_names<'a>(
        &self,
        context: &JvmContext,
        mod_path: &ModPath,
        type_name: TypeNameRef<'_>,
        mut fields: Vec<JavaField<'a>>,
        is_message: bool,
    ) -> Result<Vec<JavaField<'a>>, GenError> {
        let errors: NameErrors<'_> = NameErrors::new(Self::LANGUAGE, mod_path);
        let functions: Vec<(FieldNameRef<'a>, String)> = fields
            .iter()
            .flat_map(|field: &JavaField<'a>| {
                (field.functions().into_iter())
                    .map(|function: String| (field.schema_name, function))
            })
            .collect();
        errors.check_fields(type_name, functions.iter().cloned())?;
        for field in &mut fields {
            let name: &str = field.name.as_str();
            let is_reserved: bool = self.is_keyword(name)
                || Self::FUNCTION_NAMES.contains(&name)
                || (is_message
                    && [Self::UNKNOWN_FIELDS, Self::DROP_UNKNOWN_FIELDS].contains(&name))
                || context.is_package_root(name)
                || functions
                    .iter()
                    .any(|(_, function): &(FieldNameRef<'a>, String)| function == name);
            field.name = escape(name, is_reserved);
        }
        let getters: Vec<(FieldNameRef<'a>, String)> = fields
            .iter()
            .map(|field: &JavaField<'a>| (field.schema_name, field.name.clone()))
            .collect();
        errors.check_fields(type_name, functions.into_iter().chain(getters))?;
        Ok(fields)
    }
}

impl JavaGenerator {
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
                let name: String = upper_snake_case(Self::LANGUAGE.case_name(case));
                (
                    case.case_name(),
                    escape(name.as_str(), name == Self::CODEC_FIELD),
                )
            })
            .collect();
        self.check_case_names(mod_path, type_dec, names)
    }

    /// Gets the names of the records of the cases of a variant. (ex: `Circle`)
    ///
    /// # Note
    /// - A record named like the variant or a nested type of it gets a trailing `_`.
    /// - So does a record named like a `java.lang` type the generated code uses.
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
                    || name == Self::UNRECOGNIZED
                    || name == Self::CODEC_CLASS
                    || self.is_java_lang_type(name);
                (case.case_name(), escape(name, is_reserved))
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

impl JavaGenerator {
    //! Call Names

    /// Gets the names of the functions of the calls of the `service`. (ex: `oldPing`)
    ///
    /// # Note
    /// - A function named like a keyword or a function of every object gets a trailing `_`.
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
