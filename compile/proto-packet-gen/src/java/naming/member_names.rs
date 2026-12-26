use crate::java::{JavaGenerator, Primitive};
use crate::jvm::{JvmContext, JvmField, JvmNames};
use crate::{ESCAPE, GenError, NameErrors, escape, is_listed};
use proto_packet_tree::{
    CaseNameRef, FieldNameRef, ModPath, TypeDec, TypeNameRef, TypeTag, VariantCase, WithCaseName,
};

impl JvmField<'_> {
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

impl JvmField<'_> {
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

    /// The name of the nested class of the codec of a generated type.
    pub(crate) const CODEC_CLASS: &str = "Codec";
}

impl JavaGenerator {
    //! Type Names

    /// Gets the Java name of the `type_dec`.
    ///
    /// # Note
    /// - A type with the name of a `java.lang` type the generated code uses gets a trailing `_`.
    /// - So does a type that a member of a generated type hides. (ex: `CODEC`)
    pub(crate) fn type_name(&self, type_dec: &TypeDec) -> String {
        let name: &str = Self::LANGUAGE.type_name(type_dec);
        let is_reserved: bool = self.is_java_lang_type(name)
            || self.is_keyword(name)
            || self.is_hidden_type(type_dec, name);
        escape(name, is_reserved)
    }
}

impl JvmNames for JavaGenerator {
    fn is_keyword(&self, name: &str) -> bool {
        is_listed(Self::KEYWORDS, name)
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
        mut fields: Vec<JvmField<'a>>,
        is_message: bool,
    ) -> Result<Vec<JvmField<'a>>, GenError> {
        let errors: NameErrors<'_> = NameErrors::new(Self::LANGUAGE, mod_path);
        let functions: Vec<(FieldNameRef<'a>, String)> = fields
            .iter()
            .flat_map(|field: &JvmField<'a>| {
                (field.functions().into_iter())
                    .map(|function: String| (field.schema_name, function))
            })
            .collect();
        errors.check_fields(type_name, functions.iter().cloned())?;
        for field in &mut fields {
            let name: &str = field.name.as_str();
            let is_reserved: bool = self.is_keyword(name)
                || Self::FUNCTION_NAMES.contains(&name)
                || (is_message && Self::MESSAGE_MEMBER_NAMES.contains(&name))
                || context.is_package_root(name)
                || functions
                    .iter()
                    .any(|(_, function): &(FieldNameRef<'a>, String)| function == name);
            field.name = escape(name, is_reserved);
        }
        let getters: Vec<(FieldNameRef<'a>, String)> = fields
            .iter()
            .map(|field: &JvmField<'a>| (field.schema_name, field.name.clone()))
            .collect();
        errors.check_fields(type_name, functions.into_iter().chain(getters))?;
        Ok(fields)
    }

    /// Gets the names of the records of the cases of a variant. (ex: `Circle`)
    ///
    /// # Note
    /// - A record named like the variant, its codec or a nested type of it gets a trailing `_`.
    /// - So does a record named like a `java.lang` type the generated code uses.
    fn variant_case_names(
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
                    || name == Self::CODEC_FIELD
                    || self.is_java_lang_type(name);
                (case.case_name(), escape(name, is_reserved))
            })
            .collect();
        self.check_case_names(mod_path, type_dec, names)
    }
}
