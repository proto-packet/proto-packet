use proto_packet_tree::{
    Config, ConfigName, ConfigValue, Enum, EnumCase, Message, MessageField, Reserved, Service,
    ServiceCall, Struct, StructField, TypeTag, Variant, VariantCase, WithCallName, WithCaseName,
    WithComments, WithConfig, WithFieldName, WithReserved, WithTypeName, WithTypeTag,
};
use std::num::NonZeroU16;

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
        text.push_str(self.body_text(structure.config(), None, &members).as_str());
        text
    }

    /// Gets the schema text of the `message`.
    pub fn message_text(&self, message: &Message) -> String {
        let mut text: String = self.comments_text(message.comments());
        text.push_str(format!("message {} ", message.type_name()).as_str());
        let members: Vec<String> = message
            .fields()
            .iter()
            .map(|field: &MessageField| self.message_field_text(field))
            .collect();
        let body: String = self.body_text(message.config(), Some(message.reserved()), &members);
        text.push_str(body.as_str());
        text
    }

    /// Gets the schema text of the `enumeration`.
    pub fn enum_text(&self, enumeration: &Enum) -> String {
        let mut text: String = self.comments_text(enumeration.comments());
        text.push_str(format!("enum {} ", enumeration.type_name()).as_str());
        let members: Vec<String> = enumeration
            .cases()
            .iter()
            .map(|case: &EnumCase| self.enum_case_text(case))
            .collect();
        let body: String =
            self.body_text(enumeration.config(), Some(enumeration.reserved()), &members);
        text.push_str(body.as_str());
        text
    }

    /// Gets the schema text of the `variant`.
    pub fn variant_text(&self, variant: &Variant) -> String {
        let mut text: String = self.comments_text(variant.comments());
        text.push_str(format!("variant {} ", variant.type_name()).as_str());
        let members: Vec<String> = variant
            .cases()
            .iter()
            .map(|case: &VariantCase| self.variant_case_text(case))
            .collect();
        let body: String = self.body_text(variant.config(), Some(variant.reserved()), &members);
        text.push_str(body.as_str());
        text
    }

    /// Gets the schema text of the `service`.
    pub fn service_text(&self, service: &Service) -> String {
        let mut text: String = self.comments_text(service.comments());
        text.push_str(format!("service {} ", service.type_name()).as_str());
        let members: Vec<String> = service
            .calls()
            .iter()
            .map(|call: &ServiceCall| self.call_text(call))
            .collect();
        let body: String = self.body_text(service.config(), Some(service.reserved()), &members);
        text.push_str(body.as_str());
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

    /// Gets the schema text of the enum `case`.
    fn enum_case_text(&self, case: &EnumCase) -> String {
        let mut text: String = self.comments_text(case.comments());
        text.push_str(format!("{} = {}", case.case_name(), case.tag_number()).as_str());
        text.push_str(self.config_block_text(case.config()).as_str());
        text.push(';');
        text
    }

    /// Gets the schema text of the variant `case`.
    fn variant_case_text(&self, case: &VariantCase) -> String {
        let mut text: String = self.comments_text(case.comments());
        let boxed: &str = if case.is_boxed() { "box " } else { "" };
        let type_tag: String = self.type_tag_text(case.type_tag());
        let tag_number: NonZeroU16 = case.tag_number();
        text.push_str(format!("{}: {boxed}{type_tag} = {tag_number}", case.case_name()).as_str());
        text.push_str(self.config_block_text(case.config()).as_str());
        text.push(';');
        text
    }

    /// Gets the schema text of the service `call`.
    fn call_text(&self, call: &ServiceCall) -> String {
        let mut text: String = self.comments_text(call.comments());
        let request: String = self.type_tag_text(call.request());
        let response: String = self.type_tag_text(call.response());
        text.push_str(format!("{}: {request} returns {response}", call.call_name()).as_str());
        text.push_str(self.config_block_text(call.config()).as_str());
        text.push(';');
        text
    }

    /// Gets the schema text of the message `field`.
    fn message_field_text(&self, field: &MessageField) -> String {
        let mut text: String = self.comments_text(field.comments());
        let boxed: &str = if field.is_boxed() { "box " } else { "" };
        let type_tag: String = self.type_tag_text(field.type_tag());
        let tag_number: NonZeroU16 = field.tag_number();
        text.push_str(format!("{}: {boxed}{type_tag} = {tag_number}", field.field_name()).as_str());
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
    /// - The `config` & the `reserved` items go first, with a blank line before the `members`.
    /// - A blank line goes before each commented member after the first.
    fn body_text(
        &self,
        config: &Config,
        reserved: Option<&Reserved>,
        members: &[String],
    ) -> String {
        let reserved: String = reserved
            .map(|reserved: &Reserved| self.reserved_text(reserved))
            .unwrap_or_default();
        if members.is_empty() && config.is_empty() && reserved.is_empty() {
            return "{}".to_string();
        }
        let mut text: String = "{\n".to_string();
        text.push_str(self.config_leading_text(config).as_str());
        text.push_str(reserved.as_str());
        if !members.is_empty() && (!config.is_empty() || !reserved.is_empty()) {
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
    //! Reserved

    /// Gets the schema text of the `reserved` statements at the start of the body of a type.
    ///
    /// # Note
    /// - The tag numbers are one statement & the names are another.
    fn reserved_text(&self, reserved: &Reserved) -> String {
        let mut text: String = String::default();
        if !reserved.tag_ranges().is_empty() {
            let tags: Vec<String> = reserved
                .tag_ranges()
                .iter()
                .map(|(start, end): &(NonZeroU16, NonZeroU16)| self.tag_range_text(*start, *end))
                .collect();
            text.push_str(format!("    reserved {};\n", tags.join(", ")).as_str());
        }
        if !reserved.names().is_empty() {
            text.push_str(format!("    reserved {};\n", reserved.names().join(", ")).as_str());
        }
        text
    }

    /// Gets the schema text of the tag numbers from the `start` to the `end`. (ex: `7 to 9`)
    fn tag_range_text(&self, start: NonZeroU16, end: NonZeroU16) -> String {
        if start == end {
            start.to_string()
        } else {
            format!("{start} to {end}")
        }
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
