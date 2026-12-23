use proto_packet_tree::{
    Config, ConfigName, ConfigValue, Enum, EnumCase, Message, MessageField, Reserved, Service,
    ServiceCall, Struct, StructField, SubService, TagRange, TypeDec, TypeTag, Variant, VariantCase,
    WithCallName, WithCaseName, WithComments, WithConfig, WithDeprecated, WithFieldName,
    WithReserved, WithTypeName, WithTypeTag,
};

/// A writer of the schema text of the elements of a project.
///
/// # Note
/// - The text is for the docs of generated code, so it has the comments of each element.
/// - The text is formatted, so `packet fmt` leaves it as it is.
#[must_use]
#[derive(Copy, Clone, Debug, Default)]
pub struct SchemaWriter;

impl SchemaWriter {
    //! Type Declarations

    /// Gets the schema text of the `type_dec`.
    pub fn text(&self, type_dec: &TypeDec) -> String {
        match type_dec {
            TypeDec::Struct(structure) => self.struct_text(structure),
            TypeDec::Message(message) => self.message_text(message),
            TypeDec::Enum(enumeration) => self.enum_text(enumeration),
            TypeDec::Variant(variant) => self.variant_text(variant),
            TypeDec::Service(service) => self.service_text(service),
        }
    }

    /// Gets the schema text of the `type_dec` without its own comments, for a doc that has them.
    ///
    /// # Note
    /// - The comments of its members stay in the text.
    pub fn text_without_comments(&self, type_dec: &TypeDec) -> String {
        let mut text: String = self.text(type_dec);
        let comments: usize = self.comments_text(type_dec.comments()).len();
        text.split_off(comments)
    }

    /// Gets the schema text of the `structure`.
    pub fn struct_text(&self, structure: &Struct) -> String {
        let members: Vec<String> = structure
            .fields()
            .iter()
            .map(|field: &StructField| self.struct_field_text(field))
            .collect();
        self.type_dec_text("struct", structure, None, &members)
    }

    /// Gets the schema text of the `message`.
    pub fn message_text(&self, message: &Message) -> String {
        let members: Vec<String> = message
            .fields()
            .iter()
            .map(|field: &MessageField| self.message_field_text(field))
            .collect();
        self.type_dec_text("message", message, Some(message.reserved()), &members)
    }

    /// Gets the schema text of the `enumeration`.
    pub fn enum_text(&self, enumeration: &Enum) -> String {
        let members: Vec<String> = enumeration
            .cases()
            .iter()
            .map(|case: &EnumCase| self.enum_case_text(case))
            .collect();
        self.type_dec_text("enum", enumeration, Some(enumeration.reserved()), &members)
    }

    /// Gets the schema text of the `variant`.
    pub fn variant_text(&self, variant: &Variant) -> String {
        let members: Vec<String> = variant
            .cases()
            .iter()
            .map(|case: &VariantCase| self.variant_case_text(case))
            .collect();
        self.type_dec_text("variant", variant, Some(variant.reserved()), &members)
    }

    /// Gets the schema text of the `service`.
    ///
    /// # Note
    /// - The sub-services go before the calls.
    pub fn service_text(&self, service: &Service) -> String {
        let members: Vec<String> = service
            .sub_services()
            .iter()
            .map(|sub_service: &SubService| self.sub_service_text(sub_service))
            .chain(
                service
                    .calls()
                    .iter()
                    .map(|call: &ServiceCall| self.call_text(call)),
            )
            .collect();
        self.type_dec_text("service", service, Some(service.reserved()), &members)
    }

    /// Gets the schema text of the `type_dec` with the `keyword`.
    ///
    /// # Note
    /// - The text has the `reserved` items and then the `members`.
    fn type_dec_text<T>(
        &self,
        keyword: &str,
        type_dec: &T,
        reserved: Option<&Reserved>,
        members: &[String],
    ) -> String
    where
        T: WithComments + WithConfig + WithDeprecated + WithTypeName,
    {
        let mut text: String = self.comments_text(type_dec.comments());
        text.push_str(self.deprecated_text(type_dec));
        text.push_str(keyword);
        text.push(' ');
        text.push_str(type_dec.type_name().value());
        text.push(' ');
        text.push_str(
            self.body_text(type_dec.config(), reserved, members)
                .as_str(),
        );
        text
    }
}

impl SchemaWriter {
    //! Members

    /// Gets the schema text of the struct `field`.
    fn struct_field_text(&self, field: &StructField) -> String {
        let head: String = format!(
            "{}: {}",
            field.field_name(),
            self.member_type_text(field.type_tag(), field.is_boxed())
        );
        self.member_text(field, head.as_str())
    }

    /// Gets the schema text of the message `field`.
    fn message_field_text(&self, field: &MessageField) -> String {
        let type_tag: String = self.member_type_text(field.type_tag(), field.is_boxed());
        let head: String = format!(
            "{}: {type_tag} = {}",
            field.field_name(),
            field.tag_number()
        );
        self.member_text(field, head.as_str())
    }

    /// Gets the schema text of the enum `case`.
    fn enum_case_text(&self, case: &EnumCase) -> String {
        let head: String = format!("{} = {}", case.case_name(), case.tag_number());
        self.member_text(case, head.as_str())
    }

    /// Gets the schema text of the variant `case`.
    ///
    /// # Note
    /// - A case without a value has no type. (ex: `None = 1`)
    fn variant_case_text(&self, case: &VariantCase) -> String {
        let head: String = match case.type_tag() {
            Some(type_tag) => format!(
                "{}: {} = {}",
                case.case_name(),
                self.member_type_text(type_tag, case.is_boxed()),
                case.tag_number()
            ),
            None => format!("{} = {}", case.case_name(), case.tag_number()),
        };
        self.member_text(case, head.as_str())
    }

    /// Gets the schema text of the service `call`.
    fn call_text(&self, call: &ServiceCall) -> String {
        let request: String = self.type_tag_text(call.request());
        let response: String = self.type_tag_text(call.response());
        let head: String = format!("{}: {request} returns {response}", call.call_name());
        self.member_text(call, head.as_str())
    }

    /// Gets the schema text of the `sub_service`.
    fn sub_service_text(&self, sub_service: &SubService) -> String {
        let head: String = format!(
            "{}: {}",
            sub_service.call_name(),
            sub_service.service_name()
        );
        self.member_text(sub_service, head.as_str())
    }

    /// Gets the schema text of the `member` with the `head`, between its comments and its config.
    fn member_text<M>(&self, member: &M, head: &str) -> String
    where
        M: WithComments + WithConfig + WithDeprecated,
    {
        let mut text: String = self.comments_text(member.comments());
        text.push_str(self.deprecated_text(member));
        text.push_str(head);
        text.push_str(self.config_block_text(member.config()).as_str());
        text.push(';');
        text
    }

    /// Gets the `deprecated` keyword in front of the `element`, if it is deprecated.
    fn deprecated_text<E>(&self, element: &E) -> &'static str
    where
        E: WithDeprecated,
    {
        if element.is_deprecated() {
            "deprecated "
        } else {
            ""
        }
    }

    /// Gets the schema text of the `type_tag` of a member, with its `box` if it `is_boxed`.
    fn member_type_text(&self, type_tag: &TypeTag, is_boxed: bool) -> String {
        let boxed: &str = if is_boxed { "box " } else { "" };
        format!("{boxed}{}", self.type_tag_text(type_tag))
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
            TypeTag::Fixed(fixed) => fixed.to_string(),
            TypeTag::Probability(probability) => probability.name().to_string(),
            TypeTag::Time(time) => time.name().to_string(),
            TypeTag::Named(name) => name.to_string(),
            TypeTag::List { base } => format!("[]{}", self.type_tag_text(base)),
            TypeTag::Array { len, base } => format!("[{len}]{}", self.type_tag_text(base)),
            TypeTag::Set { base } => format!("set<{}>", self.type_tag_text(base)),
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
    /// - The `config`, the `reserved` items and the `members` are in that order.
    /// - A blank line is between each two of them.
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
        if !config.is_empty() && !reserved.is_empty() {
            text.push('\n');
        }
        text.push_str(reserved.as_str());
        if !members.is_empty() && (!config.is_empty() || !reserved.is_empty()) {
            text.push('\n');
        }
        text.push_str(self.members_text(members).as_str());
        text.push('}');
        text
    }

    /// Gets the schema text of the `members` in a body, each line indented.
    ///
    /// # Note
    /// - A blank line goes before each commented member after the first.
    fn members_text(&self, members: &[String]) -> String {
        let mut text: String = String::default();
        for (index, member) in members.iter().enumerate() {
            if index > 0 && member.starts_with("//") {
                text.push('\n');
            }
            for line in member.lines() {
                text.push_str("    ");
                text.push_str(line);
                text.push('\n');
            }
        }
        text
    }
}

impl SchemaWriter {
    //! Comments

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
    /// - The tag numbers are one statement and the names are another.
    fn reserved_text(&self, reserved: &Reserved) -> String {
        let mut text: String = String::default();
        if !reserved.tag_ranges().is_empty() {
            let tags: Vec<String> = reserved
                .tag_ranges()
                .iter()
                .map(TagRange::to_string)
                .collect();
            self.add_reserved_line(&mut text, tags.join(", ").as_str());
        }
        if !reserved.names().is_empty() {
            self.add_reserved_line(&mut text, reserved.names().join(", ").as_str());
        }
        text
    }

    /// Adds the line that reserves the `items` to the `text`.
    fn add_reserved_line(&self, text: &mut String, items: &str) {
        text.push_str("    reserved ");
        text.push_str(items);
        text.push_str(";\n");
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

    /// Gets the schema text of the `config` block after a member.
    fn config_block_text(&self, config: &Config) -> String {
        if config.is_empty() {
            return String::default();
        }
        format!(" {{\n{}}}", self.config_leading_text(config))
    }

    /// Gets the schema text of the config `value`.
    fn value_text(&self, value: &ConfigValue) -> String {
        match value {
            ConfigValue::Bool(value) => value.to_string(),
            ConfigValue::String(value) => self.string_text(value),
        }
    }

    /// Gets the schema text of the string `value`.
    ///
    /// # Note
    /// - A `"` or a `\` is escaped.
    fn string_text(&self, value: &str) -> String {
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
