use crate::{SchemaFileValidator, ValidateError, ValidateErrorReason};
use custom_string::ValidationError;
use lex::lexer::Span;
use proto_packet_parse::{ConfigTree, ConfigValueTree};
use proto_packet_tree::{Config, ConfigName, ConfigValue, TreeError};
use std::str::Chars;

impl SchemaFileValidator<'_> {
    //! Config
    //!
    //! # Note
    //! - No generator reads config yet, so no config name is known.

    /// The mods of the config names, one for each language whose generator reads them.
    pub const CONFIG_MODS: [&'static str; 0] = [];

    /// The config names for every language, which have no mod.
    pub const GENERAL_CONFIG: [&'static str; 0] = [];

    /// Validates the config of a type declaration, a field or a case.
    pub(crate) fn validate_config(&self, trees: &[ConfigTree]) -> Result<Config, ValidateError> {
        let mut config: Config = Config::default();
        for (index, tree) in trees.iter().enumerate() {
            let name: ConfigName = self.validate_config_name(tree)?;
            let value: ConfigValue = self.validate_config_value(tree.value)?;
            config.add_value(name, value).map_err(|error: TreeError| {
                self.duplicate_error(
                    error,
                    tree.name.span(),
                    trees[..index]
                        .iter()
                        .map(|earlier: &ConfigTree| earlier.name.span()),
                )
            })?;
        }
        Ok(config)
    }

    /// Validates the name of the config `tree`.
    ///
    /// # Note
    /// - A name without a mod is one of the [Self::GENERAL_CONFIG].
    /// - A name with a mod has one of the [Self::CONFIG_MODS], & its generator checks the rest.
    fn validate_config_name(&self, tree: &ConfigTree) -> Result<ConfigName, ValidateError> {
        let span: Span = tree.name.span();
        let name: ConfigName = ConfigName::new(tree.name.to_text(self.source()))
            .map_err(|error: ValidationError| ValidateError::invalid_name(span, error.message()))?;
        let is_known: bool = match name.mod_name() {
            Some(mod_name) => Self::CONFIG_MODS.contains(&mod_name.value()),
            None => Self::GENERAL_CONFIG.contains(&name.value()),
        };
        if is_known {
            Ok(name)
        } else {
            let reason: ValidateErrorReason =
                ValidateErrorReason::UnknownConfig { config_name: name };
            Err(ValidateError::new(span, reason))
        }
    }

    /// Validates a config value.
    fn validate_config_value(&self, tree: ConfigValueTree) -> Result<ConfigValue, ValidateError> {
        let value: Option<ConfigValue> = match tree {
            ConfigValueTree::Word(span) => match span.text(self.source()) {
                "true" => Some(ConfigValue::Bool(true)),
                "false" => Some(ConfigValue::Bool(false)),
                _ => None,
            },
            ConfigValueTree::String(span) => self
                .unescape(span.text(self.source()))
                .map(ConfigValue::String),
        };
        value
            .ok_or_else(|| ValidateError::new(tree.span(), ValidateErrorReason::InvalidConfigValue))
    }

    /// Gets the value of the string `text` in double quotes.
    ///
    /// # Note
    /// - A `\` escapes a `"` or a `\`, & any other escape is invalid.
    fn unescape(&self, text: &str) -> Option<String> {
        let quoted: &str = text.strip_prefix('"')?.strip_suffix('"')?;
        let mut value: String = String::with_capacity(quoted.len());
        let mut chars: Chars<'_> = quoted.chars();
        while let Some(c) = chars.next() {
            match c {
                '\\' => match chars.next() {
                    Some(escaped @ ('"' | '\\')) => value.push(escaped),
                    _ => return None,
                },
                _ => value.push(c),
            }
        }
        Some(value)
    }
}
