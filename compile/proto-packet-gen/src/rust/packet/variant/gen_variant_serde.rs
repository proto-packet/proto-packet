use crate::rust::{
    CaseContext, EmptyCaseContext, Form, RustGenerator, TypeDecContext, TypedField,
    VariantCaseContext, VariantContext,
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
    /// - Such a case is written back unchanged, and a reader that knows the case decodes it.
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
        let value_path: String = self.serde_value_path(type_ident.as_str());
        let body: String = self.variant_visit_map_body(context, value_path.as_str());
        let mut functions: Vec<String> = vec![self.gen_visit_map(body.as_str())];
        if !context.empty_cases().is_empty() {
            let body: String = self.variant_visit_str_body(context, value_path.as_str());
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
        for case in context.declared_cases() {
            arms.push(match case {
                CaseContext::Value(case) => format!(
                    "Self::{}(value) => {}::serialize_case(\"{}\", value, serializer),",
                    case.case_ident(),
                    Self::SUPPORT,
                    case.name()
                ),
                CaseContext::Empty(case) => format!(
                    "Self::{} => {}::serialize_empty_case(\"{}\", serializer),",
                    case.case_ident(),
                    Self::SUPPORT,
                    case.name()
                ),
            });
        }
        format!("match self {{ {} }}", arms.join(" "))
    }

    /// Gets the body of the `visit_map` function of the visitor of the variant.
    fn variant_visit_map_body(&self, context: &VariantContext, value_path: &str) -> String {
        let mut lines: Vec<String> = vec![format!(
            "let key: {0}::Key<'de> = {0}::case_key(&mut map)?;",
            Self::SUPPORT
        )];
        if context.is_without_cases() {
            lines.push(self.next_unrecognized_case("key.as_str()"));
            let unrecognized: String = self.unrecognized_case_value(value_path);
            lines.push(format!("let value: {value_path} = {unrecognized};"));
        } else {
            let arms: Vec<String> = self.variant_case_arms(context, value_path);
            lines.push(format!(
                "let value: {value_path} = match key.as_str() {{ {} }};",
                arms.join(" ")
            ));
        }
        lines.push(format!("{}::end_case(&mut map)?;", Self::SUPPORT));
        lines.push("Ok(value)".to_string());
        lines.join("\n")
    }

    /// Gets the body of the `visit_str` function of the visitor, for the cases without a value.
    fn variant_visit_str_body(&self, context: &VariantContext, value_path: &str) -> String {
        let mut arms: Vec<String> = context
            .empty_cases()
            .iter()
            .map(|case: &EmptyCaseContext| {
                format!(
                    "\"{}\" => Ok({value_path}::{}),",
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

    /// Gets the match arms that read each case by its name and by the text of its tag number.
    ///
    /// # Note
    /// - By its tag number, a case is the encoded bytes of a case the writer didn't know.
    /// - Any other key is an unrecognized case.
    fn variant_case_arms(&self, context: &VariantContext, value_path: &str) -> Vec<String> {
        let mut arms: Vec<String> = Vec::default();
        for case in context.declared_cases() {
            arms.extend(match case {
                CaseContext::Value(case) => self.value_case_arms(case, value_path),
                CaseContext::Empty(case) => self.empty_case_arms(case, value_path),
            });
        }
        arms.push(format!(
            "key => {{ {} {} }}",
            self.next_unrecognized_case("key"),
            self.unrecognized_case_value(value_path)
        ));
        arms
    }

    /// Gets the match arms that read the `case` by its name and by the text of its tag number.
    fn value_case_arms(&self, case: &VariantCaseContext, value_path: &str) -> [String; 2] {
        let base: String = self.stored_value_type(case);
        [
            format!(
                "\"{}\" => {value_path}::{}({}::next_value::<{base}, _>(&mut map)?),",
                case.name(),
                case.case_ident(),
                Self::SUPPORT
            ),
            self.variant_encoded_arm(case, value_path),
        ]
    }

    /// Gets the match arm that reads the encoded bytes of the `case` by its tag number.
    fn variant_encoded_arm(&self, case: &VariantCaseContext, value_path: &str) -> String {
        let encoded: String = self.serde_encoded_value(case.value_type(), case.is_boxed());
        format!(
            "\"{}\" => {value_path}::{}({encoded}),",
            case.tag_number(),
            case.case_ident()
        )
    }

    /// Gets the match arms that read the `case` without a value by its name and by its tag number.
    ///
    /// # Note
    /// - By its name, the case is a unit value, and by its tag number it is bytes without any.
    fn empty_case_arms(&self, case: &EmptyCaseContext, value_path: &str) -> [String; 2] {
        let value: String = format!("{value_path}::{}", case.case_ident());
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

    /// Gets the statement that reads the tag number and the value of an unrecognized case.
    fn next_unrecognized_case(&self, key: &str) -> String {
        format!(
            "let (tag_number, value): ({}, Vec<u8>) = {}::next_unrecognized_case({key}, &mut map)?;",
            Self::TAG_NUMBER,
            Self::SUPPORT
        )
    }

    /// Gets the expression of the unrecognized case of the variant with the `value_path`.
    fn unrecognized_case_value(&self, value_path: &str) -> String {
        format!(
            "{value_path}::{}({}::UnrecognizedCase {{ tag_number, value }})",
            Self::UNRECOGNIZED,
            Self::UNRECOGNIZED_MOD
        )
    }
}
