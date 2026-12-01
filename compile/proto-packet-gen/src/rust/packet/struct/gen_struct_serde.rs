use crate::rust::{
    Form, RustGenerator, StructContext, StructFieldContext, TypeDecContext, TypedField,
};
use code_gen::{Block, WithStatements};
use proto_packet_tree::TypeTag;

impl RustGenerator {
    //! Struct Serde

    /// Adds the serde impls of the struct to the `block`.
    ///
    /// # Note
    /// - In a text format, a struct is a map by field name.
    /// - An absent optional field is left out.
    /// - A `null` optional field is absent, unless its base type is optional.
    /// - In a binary format, a struct is a tuple of its fields, in the order they are declared.
    pub(crate) fn add_struct_serde(&self, context: &StructContext, block: &mut Block) {
        let type_ident: String = self.form_ident(context, Form::Native);
        let serialize: String = self.struct_serialize(context);
        let deserialize: String = self.struct_deserialize(context, type_ident.as_str());
        self.add_serde_impls(block, &type_ident, &serialize, &deserialize, false);
        block.add_empty_line();
        let functions: [String; 2] = [
            self.struct_visit_map(type_ident.as_str(), context.fields()),
            self.struct_visit_seq(type_ident.as_str(), context.fields()),
        ];
        block.add_literal(self.gen_serde_visitor(&type_ident, context.name(), &functions));
    }

    /// Gets the body of the `serialize` function of the struct.
    fn struct_serialize(&self, context: &StructContext) -> String {
        let fields: &[StructFieldContext] = context.fields();
        let mutable: &str = if fields.is_empty() { "" } else { "mut " };
        let mut lines: Vec<String> = vec![format!(
            "let {mutable}fields: {0}::StructSerializer<S> = {0}::StructSerializer::new(serializer, \"{1}\", {2}, {3})?;",
            Self::SUPPORT,
            context.name(),
            fields.len(),
            self.struct_absent_count(fields)
        )];
        for field in fields {
            let function: &str = if field.is_optional() {
                "serialize_optional_field"
            } else {
                "serialize_field"
            };
            let (name, ident): (&str, &str) = (field.name(), field.ident());
            lines.push(format!("fields.{function}(\"{name}\", &self.{ident})?;"));
        }
        lines.push("fields.end()".to_string());
        lines.join("\n")
    }

    /// Gets the expression of the number of absent optional `fields` of the struct.
    fn struct_absent_count(&self, fields: &[StructFieldContext]) -> String {
        let terms: Vec<String> = fields
            .iter()
            .filter(|field: &&StructFieldContext| field.is_optional())
            .map(|field: &StructFieldContext| {
                format!("usize::from(self.{}.is_none())", field.ident())
            })
            .collect();
        if terms.is_empty() {
            "0".to_string()
        } else {
            terms.join(" + ")
        }
    }

    /// Gets the body of the `deserialize` function of the struct with the `type_ident`.
    fn struct_deserialize(&self, context: &StructContext, type_ident: &str) -> String {
        let names: Vec<String> = context
            .fields()
            .iter()
            .map(|field: &StructFieldContext| format!("\"{}\"", field.name()))
            .collect();
        format!(
            "{}::deserialize_struct(deserializer, \"{}\", &[{}], {type_ident}Visitor)",
            Self::SUPPORT,
            context.name(),
            names.join(", ")
        )
    }

    /// Gets the `visit_map` function of the visitor of a struct with the `fields`.
    ///
    /// # Note
    /// - A text format reads a struct through it.
    /// - Each field is set in a variable named after it with a trailing `_`.
    /// - A name in a schema can't end with a `_`, so the variable is never a keyword.
    fn struct_visit_map(&self, type_ident: &str, fields: &[StructFieldContext]) -> String {
        let mut lines: Vec<String> = fields
            .iter()
            .map(|field: &StructFieldContext| {
                let base: String = self.struct_serde_base_type(field);
                format!("let mut {}_: Option<{base}> = None;", field.name())
            })
            .collect();
        lines.push(self.struct_visit_keys(fields));
        let values: Vec<String> = fields
            .iter()
            .map(|field: &StructFieldContext| self.struct_serde_field_value(field))
            .collect();
        lines.push(format!("Ok({type_ident} {{ {} }})", values.join(", ")));
        self.gen_visit_map(lines.join("\n").as_str())
    }

    /// Gets the loop that sets the variables of the `fields` from the keys of a struct's map.
    ///
    /// # Note
    /// - A field the reader doesn't know is skipped.
    fn struct_visit_keys(&self, fields: &[StructFieldContext]) -> String {
        if fields.is_empty() {
            return format!(
                "while {0}::next_key(&mut map)?.is_some() {{ {0}::skip_value(&mut map)?; }}",
                Self::SUPPORT
            );
        }
        let mut arms: Vec<String> = fields
            .iter()
            .map(|field: &StructFieldContext| self.struct_serde_field_arm(field))
            .collect();
        arms.push(format!("_ => {}::skip_value(&mut map)?,", Self::SUPPORT));
        format!(
            "while let Some(key) = {}::next_key(&mut map)? {{ match key.as_str() {{ {} }} }}",
            Self::SUPPORT,
            arms.join(" ")
        )
    }

    /// Gets the match arm that reads the `field` into its variable.
    fn struct_serde_field_arm(&self, field: &StructFieldContext) -> String {
        let is_base_optional: bool = matches!(field.type_tag(), TypeTag::Option { .. });
        let base: String = self.struct_serde_base_type(field);
        let value: String =
            self.serde_field_value(base.as_str(), field.is_optional(), is_base_optional);
        format!(
            "\"{0}\" => {1}::set_field(&mut {0}_, {value}, \"{0}\")?,",
            field.name(),
            Self::SUPPORT
        )
    }

    /// Gets the value of the `field` in the struct the visitor makes, from its variable.
    ///
    /// # Note
    /// - A field that isn't optional must be present.
    fn struct_serde_field_value(&self, field: &StructFieldContext) -> String {
        if field.is_optional() {
            format!("{}: {}_", field.ident(), field.name())
        } else {
            format!(
                "{}: {}::required_field({2}_, \"{2}\")?",
                field.ident(),
                Self::SUPPORT,
                field.name()
            )
        }
    }

    /// Gets the `visit_seq` function of the visitor of a struct with the `fields`.
    ///
    /// # Note
    /// - A binary format reads a struct through it, with the fields in the order they are declared.
    fn struct_visit_seq(&self, type_ident: &str, fields: &[StructFieldContext]) -> String {
        let values: Vec<String> = fields
            .iter()
            .enumerate()
            .map(|(index, field): (usize, &StructFieldContext)| {
                format!(
                    "{}: {}::next_element::<{}, _>(&mut seq, {index}, &self)?",
                    field.ident(),
                    Self::SUPPORT,
                    self.native_stored_type(field)
                )
            })
            .collect();
        format!(
            "fn visit_seq<A>(self, {}seq: A) -> Result<Self::Value, A::Error> where A: {}::de::SeqAccess<'de>, {{ Ok({type_ident} {{ {} }}) }}",
            if fields.is_empty() { "_" } else { "mut " },
            Self::SERDE,
            values.join(", ")
        )
    }

    /// Gets the Rust type of the value of the `field` without its presence, as the struct holds it.
    fn struct_serde_base_type(&self, field: &StructFieldContext) -> String {
        let base: String = self.rust_type(field.type_tag()).to_string();
        self.serde_boxed_type(base.as_str(), field.is_boxed())
    }
}
