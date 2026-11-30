use proto_packet_tree::{
    Config, ConfigName, ConfigValue, Struct, StructField, TypeTag, WithComments, WithConfig,
    WithFieldName, WithTypeName, WithTypeTag,
};

/// A writer of the schema text of the elements of a project.
///
/// # Note
/// - The text is for the docs of generated code, so it has the comments of each element.
#[must_use]
#[derive(Copy, Clone, Debug, Default)]
pub struct SchemaWriter;

impl SchemaWriter {
    //! Type Declarations

    /// Gets the schema text of the `structure`.
    pub fn struct_text(&self, structure: &Struct) -> String {
        let mut text: String = self.comments_text(structure.comments());
        text.push_str(format!("struct {} ", structure.type_name()).as_str());
        let members: Vec<String> = structure
            .fields()
            .iter()
            .map(|field: &StructField| self.field_text(field))
            .collect();
        text.push_str(self.body_text(structure.config(), &members).as_str());
        text
    }

    /// Gets the schema text of the struct `field`.
    fn field_text(&self, field: &StructField) -> String {
        let mut text: String = self.comments_text(field.comments());
        let boxed: &str = if field.is_boxed() { "box " } else { "" };
        let type_tag: String = self.type_tag_text(field.type_tag());
        text.push_str(format!("{}: {boxed}{type_tag}", field.field_name()).as_str());
        text.push_str(self.config_block_text(field.config()).as_str());
        text.push(';');
        text
    }
}

impl SchemaWriter {
    //! Type Tags

    /// Gets the schema text of the `type_tag`. (ex: `map<string, []u8>`)
    pub fn type_tag_text(&self, type_tag: &TypeTag) -> String {
        match type_tag {
            TypeTag::General(general) => general.name().to_string(),
            TypeTag::Integer(integer) => integer.name().to_string(),
            TypeTag::Float(float) => float.name().to_string(),
            TypeTag::Time(time) => time.name().to_string(),
            TypeTag::Named(name) => name.to_string(),
            TypeTag::List { base } => format!("[]{}", self.type_tag_text(base)),
            TypeTag::Array { len, base } => format!("[{len}]{}", self.type_tag_text(base)),
            TypeTag::Map { key, value } => format!(
                "map<{}, {}>",
                self.type_tag_text(key),
                self.type_tag_text(value)
            ),
            TypeTag::Option { base } => format!("option<{}>", self.type_tag_text(base)),
        }
    }
}

impl SchemaWriter {
    //! Bodies

    /// Gets the schema text of the body of a type, from its `{` to its `}`.
    ///
    /// # Note
    /// - The `config` goes first, with a blank line after it when there are `members`.
    /// - A blank line goes before each commented member after the first.
    fn body_text(&self, config: &Config, members: &[String]) -> String {
        if members.is_empty() && config.is_empty() {
            return "{}".to_string();
        }
        let mut text: String = "{\n".to_string();
        text.push_str(self.config_leading_text(config).as_str());
        if !members.is_empty() && !config.is_empty() {
            text.push('\n');
        }
        for (index, member) in members.iter().enumerate() {
            if index > 0 && member.starts_with("//") {
                text.push('\n');
            }
            for line in member.lines() {
                text.push_str(format!("    {line}\n").as_str());
            }
        }
        text.push('}');
        text
    }

    /// Gets the schema text of the `comments` of an element, one line each.
    fn comments_text(&self, comments: &[String]) -> String {
        comments
            .iter()
            .map(|comment: &String| format!("//{comment}\n"))
            .collect()
    }
}

impl SchemaWriter {
    //! Config

    /// Gets the schema text of the `config` at the start of the body of a type.
    fn config_leading_text(&self, config: &Config) -> String {
        config
            .iter()
            .map(|(name, value): (&ConfigName, &ConfigValue)| {
                format!("    config {name} = {};\n", self.value_text(value))
            })
            .collect()
    }

    /// Gets the schema text of the `config` block after a member, which is empty without config.
    fn config_block_text(&self, config: &Config) -> String {
        if config.is_empty() {
            return String::default();
        }
        let lines: String = config
            .iter()
            .map(|(name, value): (&ConfigName, &ConfigValue)| {
                format!("    config {name} = {};\n", self.value_text(value))
            })
            .collect();
        format!(" {{\n{lines}}}")
    }

    /// Gets the schema text of the config `value`.
    ///
    /// # Note
    /// - A `"` or a `\` in a string is escaped.
    fn value_text(&self, value: &ConfigValue) -> String {
        match value {
            ConfigValue::Bool(value) => value.to_string(),
            ConfigValue::String(value) => {
                let mut text: String = String::with_capacity(value.len() + 2);
                text.push('"');
                for c in value.chars() {
                    if matches!(c, '"' | '\\') {
                        text.push('\\');
                    }
                    text.push(c);
                }
                text.push('"');
                text
            }
        }
    }
}
