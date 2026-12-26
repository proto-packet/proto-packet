use crate::jvm::{JvmContext, JvmField, JvmNames};
use crate::kotlin::KotlinGenerator;
use crate::{GenError, NameErrors, escape, is_listed};
use proto_packet_tree::{
    CaseNameRef, FieldNameRef, ModPath, TypeDec, TypeNameRef, VariantCase, WithCaseName,
};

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

    /// The name of the private object of the codecs of the cases of a variant.
    pub(crate) const CODECS: &str = "Codecs";

    /// The name of a companion object, which a type can't have.
    pub(crate) const COMPANION: &str = "Companion";
}

impl KotlinGenerator {
    //! Type Names

    /// Gets the Kotlin name of the `type_dec`.
    ///
    /// # Note
    /// - A type that a member of a generated type hides gets a trailing `_`. (ex: `Companion`)
    pub(crate) fn type_name(&self, type_dec: &TypeDec) -> String {
        let name: &str = Self::LANGUAGE.type_name(type_dec);
        let is_reserved: bool =
            self.is_keyword(name) || name == Self::COMPANION || self.is_hidden_type(type_dec, name);
        escape(name, is_reserved)
    }
}

impl JvmNames for KotlinGenerator {
    fn is_keyword(&self, name: &str) -> bool {
        is_listed(Self::KEYWORDS, name)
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
        mut fields: Vec<JvmField<'a>>,
        is_message: bool,
    ) -> Result<Vec<JvmField<'a>>, GenError> {
        for field in &mut fields {
            let name: &str = field.name.as_str();
            let is_reserved: bool = self.is_keyword(name)
                || Self::FUNCTION_NAMES.contains(&name)
                || (is_message && Self::MESSAGE_MEMBER_NAMES.contains(&name))
                || context.is_package_root(name);
            field.name = escape(name, is_reserved);
        }
        let names: Vec<(FieldNameRef<'a>, String)> = fields
            .iter()
            .flat_map(|field: &JvmField<'a>| {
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

    /// Gets the names of the classes of the cases of a variant. (ex: `Circle`)
    ///
    /// # Note
    /// - A class named like the variant, its codec or a nested type of it gets a trailing `_`.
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
                    || [
                        Self::UNRECOGNIZED,
                        Self::CODECS,
                        Self::COMPANION,
                        Self::CODEC_FIELD,
                    ]
                    .contains(&name);
                (
                    case.case_name(),
                    escape(self.ident(name).as_str(), is_reserved),
                )
            })
            .collect();
        self.check_case_names(mod_path, type_dec, names)
    }
}
