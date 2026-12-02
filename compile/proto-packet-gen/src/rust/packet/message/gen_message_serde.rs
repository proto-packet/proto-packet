use crate::rust::{
    Form, MessageContext, MessageFieldContext, RustGenerator, TypeDecContext, TypedField,
};
use code_gen::{Block, WithStatements};
use proto_packet_tree::TypeTag;

impl RustGenerator {
    //! Message Serde

    /// Adds the serde impls of the message to the `block`.
    ///
    /// # Note
    /// - A message is a map by field name, with the fields that are present.
    /// - In a binary format, a message is its encoded bytes, since it can't skip unknown fields.
    /// - A field the message doesn't know is the text of its tag number & its encoded bytes.
    /// - Such a field is written back unchanged, & a reader that knows the field decodes it.
    /// - A field with a name the reader doesn't know is skipped.
    /// - A `null` optional field is absent, unless its base type is optional.
    pub(crate) fn add_message_serde(&self, context: &MessageContext, block: &mut Block) {
        let type_ident: String = self.form_ident(context, Form::Native);
        let serialize: String = self.message_serialize(context);
        let deserialize: String = format!(
            "{}::deserialize_message(deserializer, {type_ident}Visitor)",
            Self::SUPPORT
        );
        self.add_serde_impls(block, &type_ident, &serialize, &deserialize, false);
        block.add_empty_line();
        let body: String = self.message_visit_map_body(context, type_ident.as_str());
        let functions: [String; 1] = [self.gen_visit_map(body.as_str())];
        block.add_literal(self.gen_serde_visitor(&type_ident, context.name(), &functions));
    }

    /// Gets the body of the `serialize` function of the message.
    fn message_serialize(&self, context: &MessageContext) -> String {
        let mut len: Vec<String> = context
            .fields()
            .iter()
            .map(|field: &MessageFieldContext| {
                format!("usize::from(self.{}.is_some())", field.ident())
            })
            .collect();
        len.push(format!("self.{}.len()", Self::UNKNOWN_FIELDS));
        let mut lines: Vec<String> = vec![
            format!(
                "if !serializer.is_human_readable() {{ return {}::serialize_encoded_message(self, serializer); }}",
                Self::SUPPORT
            ),
            format!("let len: usize = {};", len.join(" + ")),
            "let mut map: S::SerializeMap = serializer.serialize_map(Some(len))?;".to_string(),
        ];
        lines.extend(
            context
                .fields()
                .iter()
                .map(|field: &MessageFieldContext| self.message_field_entry(field)),
        );
        lines.push(format!(
            "{}::serialize_unknown_fields(&mut map, &self.{})?;",
            Self::SUPPORT,
            Self::UNKNOWN_FIELDS
        ));
        lines.push(format!("{}::ser::SerializeMap::end(map)", Self::SERDE));
        lines.join("\n")
    }

    /// Gets the statement that writes the `field` to the map when it is present.
    ///
    /// # Note
    /// - A field is written as the `Option` that is read.
    /// - So a format that isn't self-describing reads it back.
    /// - A field of an optional type is its own `Option`.
    fn message_field_entry(&self, field: &MessageFieldContext) -> String {
        if matches!(field.type_tag(), TypeTag::Option { .. }) {
            format!(
                "if let Some(value) = &self.{} {{ {}::serialize_entry(&mut map, \"{}\", value)?; }}",
                field.ident(),
                Self::SUPPORT,
                field.name()
            )
        } else {
            format!(
                "if self.{0}.is_some() {{ {1}::serialize_entry(&mut map, \"{2}\", &self.{0})?; }}",
                field.ident(),
                Self::SUPPORT,
                field.name()
            )
        }
    }

    /// Gets the body of the `visit_map` function of the visitor of the message.
    fn message_visit_map_body(&self, context: &MessageContext, type_ident: &str) -> String {
        let unknown: String = format!(
            "{}::add_unknown_field(&mut message.{}, key, &mut map)?",
            Self::SUPPORT,
            Self::UNKNOWN_FIELDS
        );
        let mut lines: Vec<String> = vec![format!(
            "let mut message: {type_ident} = <{type_ident} as Default>::default();"
        )];
        if context.fields().is_empty() {
            lines.push(format!(
                "while let Some(key) = {}::next_key(&mut map)? {{ let key: &str = key.as_str(); {unknown}; }}",
                Self::SUPPORT
            ));
        } else {
            let mut arms: Vec<String> = context
                .fields_by_tag()
                .into_iter()
                .flat_map(|field: &MessageFieldContext| self.message_field_arms(field))
                .collect();
            arms.push(format!("key => {unknown},"));
            lines.push(format!(
                "while let Some(key) = {}::next_key(&mut map)? {{ match key.as_str() {{ {} }} }}",
                Self::SUPPORT,
                arms.join(" ")
            ));
        }
        lines.push("Ok(message)".to_string());
        lines.join("\n")
    }

    /// Gets the match arms that read the `field` by its name & by the text of its tag number.
    ///
    /// # Note
    /// - By its tag number, the field is the encoded bytes of a field the writer didn't know.
    fn message_field_arms(&self, field: &MessageFieldContext) -> [String; 2] {
        let is_base_optional: bool = matches!(field.type_tag(), TypeTag::Option { .. });
        let base: String = self.serde_boxed_type(field.value_type(), field.is_boxed());
        let value: String = self.serde_field_value(base.as_str(), true, is_base_optional);
        let encoded: String = self.serde_encoded_value(field.value_type(), field.is_boxed());
        [
            format!(
                "\"{0}\" => {1}::set_field(&mut message.{2}, {value}, \"{0}\")?,",
                field.name(),
                Self::SUPPORT,
                field.ident()
            ),
            format!(
                "\"{}\" => {}::set_field(&mut message.{}, Some({encoded}), \"{}\")?,",
                field.tag_number(),
                Self::SUPPORT,
                field.ident(),
                field.name()
            ),
        ]
    }
}
