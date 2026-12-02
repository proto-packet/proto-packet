use crate::rust::{
    EmptyCaseContext, Form, RustGenerator, TypeDecContext, TypedField, VariantCaseContext,
    VariantContext,
};
use code_gen::{Block, WithStatements};

impl RustGenerator {
    //! Variant Serde

    /// Adds the serde impls of the variant to the `block`.
    ///
    /// # Note
    /// - A variant is a map of the name of its case to its value. (ex: `{"Circle": 5}`)
    /// - In a text format, a case without a value is its name. (ex: `"None"`)
    /// - In a binary format, it is a map of its name to a unit value, as the other cases are.
    /// - An unrecognized case is a map of the text of its tag number to its encoded bytes.
    /// - Such a case is written back unchanged, & a reader that knows the case decodes it.
    /// - A case with a name the reader doesn't know is an error.
    pub(crate) fn add_variant_serde(&self, context: &VariantContext, block: &mut Block) {
        let type_ident: String = self.form_ident(context, Form::Native);
        let serialize: String = self.variant_serialize(context);
        let deserialize: String = format!(
            "{}::deserialize_variant(deserializer, {type_ident}Visitor)",
            Self::SUPPORT
        );
        self.add_serde_impls(block, &type_ident, &serialize, &deserialize, false);
        block.add_empty_line();
        let body: String = self.variant_visit_map_body(context, type_ident.as_str());
        let mut functions: Vec<String> = vec![self.gen_visit_map(body.as_str())];
        if !context.empty_cases().is_empty() {
            let body: String = self.variant_visit_str_body(context, type_ident.as_str());
            functions.push(self.gen_visit_str(body.as_str()));
        }
        block.add_literal(self.gen_serde_visitor(&type_ident, context.name(), &functions));
    }

    /// Gets the body of the `serialize` function of the variant.
    fn variant_serialize(&self, context: &VariantContext) -> String {
        let mut arms: Vec<String> = vec![format!(
            "Self::{}(unrecognized) => {}::serialize_unrecognized_case(unrecognized.tag_number, unrecognized.value.as_slice(), serializer),",
            Self::UNRECOGNIZED,
            Self::SUPPORT
        )];
        for case in context.fields() {
            arms.push(format!(
                "Self::{}(value) => {}::serialize_case(\"{}\", value, serializer),",
                case.case_ident(),
                Self::SUPPORT,
                case.name()
            ));
        }
        for case in context.empty_cases() {
            arms.push(format!(
                "Self::{} => {}::serialize_empty_case(\"{}\", serializer),",
                case.case_ident(),
                Self::SUPPORT,
                case.name()
            ));
        }
        format!("match self {{ {} }}", arms.join(" "))
    }

    /// Gets the body of the `visit_map` function of the visitor of the variant.
    fn variant_visit_map_body(&self, context: &VariantContext, type_ident: &str) -> String {
        let mut lines: Vec<String> = vec![format!(
            "let key: {0}::Key<'de> = {0}::case_key(&mut map)?;",
            Self::SUPPORT
        )];
        if !context.has_cases() {
            lines.push(self.next_unrecognized_case("key.as_str()"));
            let unrecognized: String = self.unrecognized_case_value(type_ident);
            lines.push(format!("let value: {type_ident} = {unrecognized};"));
        } else {
            let arms: Vec<String> = self.variant_case_arms(context, type_ident);
            lines.push(format!(
                "let value: {type_ident} = match key.as_str() {{ {} }};",
                arms.join(" ")
            ));
        }
        lines.push(format!("{}::end_case(&mut map)?;", Self::SUPPORT));
        lines.push("Ok(value)".to_string());
        lines.join("\n")
    }

    /// Gets the body of the `visit_str` function of the visitor, for the cases without a value.
    fn variant_visit_str_body(&self, context: &VariantContext, type_ident: &str) -> String {
        let mut arms: Vec<String> = context
            .empty_cases()
            .iter()
            .map(|case: &EmptyCaseContext| {
                format!(
                    "\"{}\" => Ok({type_ident}::{}),",
                    case.name(),
                    case.case_ident()
                )
            })
            .collect();
        arms.push(format!(
            "text => Err({}::unknown_case(text)),",
            Self::SUPPORT
        ));
        format!("match text {{ {} }}", arms.join(" "))
    }

    /// Gets the match arms that read each case by its name & by the text of its tag number.
    ///
    /// # Note
    /// - By its tag number, a case is the encoded bytes of a case the writer didn't know.
    /// - Any other key is an unrecognized case.
    fn variant_case_arms(&self, context: &VariantContext, type_ident: &str) -> Vec<String> {
        let mut arms: Vec<String> = Vec::default();
        for case in context.fields() {
            let base: String = self.serde_boxed_type(case.value_type(), case.is_boxed());
            arms.push(format!(
                "\"{}\" => {type_ident}::{}({}::next_value::<{base}, _>(&mut map)?),",
                case.name(),
                case.case_ident(),
                Self::SUPPORT
            ));
            arms.push(self.variant_encoded_arm(case, type_ident));
        }
        for case in context.empty_cases() {
            arms.extend(self.empty_case_arms(case, type_ident));
        }
        arms.push(format!(
            "key => {{ {} {} }}",
            self.next_unrecognized_case("key"),
            self.unrecognized_case_value(type_ident)
        ));
        arms
    }

    /// Gets the match arm that reads the encoded bytes of the `case` by its tag number.
    fn variant_encoded_arm(&self, case: &VariantCaseContext, type_ident: &str) -> String {
        let encoded: String = self.serde_encoded_value(case.value_type(), case.is_boxed());
        format!(
            "\"{}\" => {type_ident}::{}({encoded}),",
            case.tag_number(),
            case.case_ident()
        )
    }

    /// Gets the match arms that read the `case` without a value by its name & by its tag number.
    ///
    /// # Note
    /// - By its name, the case is a unit value, & by its tag number it is bytes without any.
    fn empty_case_arms(&self, case: &EmptyCaseContext, type_ident: &str) -> [String; 2] {
        let value: String = format!("{type_ident}::{}", case.case_ident());
        [
            format!(
                "\"{}\" => {{ {}::next_empty_value(&mut map)?; {value} }}",
                case.name(),
                Self::SUPPORT
            ),
            format!(
                "\"{}\" => {{ {}::next_encoded_empty_value(&mut map)?; {value} }}",
                case.tag_number(),
                Self::SUPPORT
            ),
        ]
    }

    /// Gets the statement that reads the tag number & the value of an unrecognized case.
    fn next_unrecognized_case(&self, key: &str) -> String {
        format!(
            "let (tag_number, value): ({}, Vec<u8>) = {}::next_unrecognized_case({key}, &mut map)?;",
            Self::TAG_NUMBER,
            Self::SUPPORT
        )
    }

    /// Gets the expression of the unrecognized case of the variant with the `type_ident`.
    fn unrecognized_case_value(&self, type_ident: &str) -> String {
        format!(
            "{type_ident}::{}({}::UnrecognizedCase {{ tag_number, value }})",
            Self::UNRECOGNIZED,
            Self::UNRECOGNIZED_MOD
        )
    }
}
