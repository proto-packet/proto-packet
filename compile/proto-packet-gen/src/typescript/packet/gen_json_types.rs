use crate::Docs;
use crate::typescript::packet::gen_cases::{CaseShape, CaseType};
use crate::typescript::{FileContext, ScriptCode};
use proto_packet_tree::{
    Enum, EnumCase, Message, MessageField, Struct, StructField, TypeDec, TypeTag, Variant,
    WithCaseName, WithFieldName, WithTypeTag,
};

/// The type of the JSON of an unknown case of an enum, which is its tag number.
const UNKNOWN_ENUM_CASE: &str = "number";

/// The type of the JSON of an unknown case of a variant, which is its bytes by its tag number.
///
/// # Note
/// - The `object` rules out text, which has a character by each number.
const UNKNOWN_VARIANT_CASE: &str = "object & { [tag: number]: string }";

/// A field of a struct or a message, while the type of its JSON is generated.
struct JsonField<'a> {
    /// The docs.
    docs: Docs,

    /// The key, which is its schema name, with a `?` when it can be absent.
    key: String,

    /// The type of the value.
    type_tag: &'a TypeTag,
}

impl FileContext<'_> {
    //! JSON Types

    /// Writes the type of the JSON of the `type_dec`, after its doc comment.
    ///
    /// # Note
    /// - The fields and the cases have their schema names, since the JSON has them.
    /// - A service has no values, so it has no type.
    /// - The doc has no schema text, which is as long as the type and has the same comments.
    pub(crate) fn gen_json_type(&mut self, code: &mut ScriptCode, type_dec: &TypeDec) {
        if matches!(type_dec, TypeDec::Service(_)) {
            return;
        }
        let name: String = self.generator().type_name(type_dec);
        code.docs(&Docs::of_member(type_dec));
        match type_dec {
            TypeDec::Struct(structure) => self.gen_json_struct(code, name.as_str(), structure),
            TypeDec::Message(message) => self.gen_json_message(code, name.as_str(), message),
            TypeDec::Enum(enumeration) => Self::gen_json_enum(code, name.as_str(), enumeration),
            TypeDec::Variant(variant) => self.gen_json_variant(code, name.as_str(), variant),
            TypeDec::Service(_) => {}
        }
    }

    /// Writes the type of the JSON of the `structure` with the `name`.
    ///
    /// # Note
    /// - An optional field is left out when it is absent, and every other field is always there.
    fn gen_json_struct(&mut self, code: &mut ScriptCode, name: &str, structure: &Struct) {
        let fields: Vec<JsonField<'_>> = structure
            .fields()
            .iter()
            .map(|field: &StructField| {
                let optional: &str = if field.is_optional() { "?" } else { "" };
                JsonField {
                    docs: Docs::of_member(field),
                    key: format!("{}{optional}", field.field_name()),
                    type_tag: field.base_type_tag(),
                }
            })
            .collect();
        self.gen_json_fields(code, name, fields.as_slice());
    }

    /// Writes the type of the JSON of the `message` with the `name`.
    ///
    /// # Note
    /// - Each field is left out when it is absent.
    /// - An unknown field is there by its tag number, which a type doesn't rule out.
    fn gen_json_message(&mut self, code: &mut ScriptCode, name: &str, message: &Message) {
        let fields: Vec<JsonField<'_>> = message
            .fields()
            .iter()
            .map(|field: &MessageField| JsonField {
                docs: Docs::of_member(field),
                key: format!("{}?", field.field_name()),
                type_tag: field.type_tag(),
            })
            .collect();
        self.gen_json_fields(code, name, fields.as_slice());
    }

    /// Writes the interface with the `name` of the `fields`.
    ///
    /// # Note
    /// - Without fields it is an object that can't have any, since an empty interface is any value.
    fn gen_json_fields(&mut self, code: &mut ScriptCode, name: &str, fields: &[JsonField]) {
        if fields.is_empty() {
            code.line(format!("export type {name} = {{ [key: string]: never }};"));
            return;
        }
        code.open(format!("export interface {name} {{"));
        for (index, field) in fields.iter().enumerate() {
            let annotation: String = self.json_type(field.type_tag);
            let doc: Vec<String> = ScriptCode::doc_lines(&field.docs);
            Self::gen_member_doc(code, index, doc.as_slice());
            code.annotated(
                format!("{}: ", field.key).as_str(),
                annotation.as_str(),
                ";",
            );
        }
        code.close("}");
    }

    /// Writes the type of the JSON of the `enumeration` with the `name`.
    fn gen_json_enum(code: &mut ScriptCode, name: &str, enumeration: &Enum) {
        let cases: Vec<CaseType> =
            Self::enum_cases(enumeration, |case: &EnumCase| case.case_name().value());
        Self::gen_cases_type(code, name, cases.as_slice(), UNKNOWN_ENUM_CASE);
    }

    /// Writes the type of the JSON of the `variant` with the `name`.
    ///
    /// # Note
    /// - A case is an object of its name and its value, or only its name when it has no value.
    fn gen_json_variant(&mut self, code: &mut ScriptCode, name: &str, variant: &Variant) {
        let mut cases: Vec<CaseType> = Vec::default();
        for case in variant.cases() {
            let mut doc: ScriptCode = ScriptCode::default();
            doc.docs(&Docs::of_member(case));
            let case_name: String = case.case_name().to_string();
            cases.push(CaseType {
                doc: doc.into(),
                shape: match case.type_tag() {
                    Some(type_tag) => {
                        CaseShape::Object(vec![(case_name, self.json_type(type_tag))])
                    }
                    None => CaseShape::Literal(format!("'{case_name}'")),
                },
            });
        }
        let unknown: String = if cases.is_empty() {
            UNKNOWN_VARIANT_CASE.to_string()
        } else {
            format!("({UNKNOWN_VARIANT_CASE})")
        };
        Self::gen_cases_type(code, name, cases.as_slice(), unknown.as_str());
    }
}
