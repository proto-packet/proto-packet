use crate::{ConfigName, ConfigValue, TreeError};

/// The config of an element.
///
/// # Contract
/// - No two values have the same name.
#[must_use]
#[derive(Clone, Eq, PartialEq, Hash, Debug, Default)]
pub struct Config {
    values: Vec<(ConfigName, ConfigValue)>,
}

impl Config {
    //! Values

    /// Gets each value with its name.
    pub fn iter(&self) -> impl Iterator<Item = (&ConfigName, &ConfigValue)> {
        self.values
            .iter()
            .map(|(name, value): &(ConfigName, ConfigValue)| (name, value))
    }

    /// Gets the value with the `name`.
    #[must_use]
    pub fn value_with_name(&self, name: &str) -> Option<&ConfigValue> {
        self.iter()
            .find(|(value_name, _): &(&ConfigName, &ConfigValue)| *value_name == name)
            .map(|(_, value): (&ConfigName, &ConfigValue)| value)
    }

    /// Checks if there are no values.
    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.values.is_empty()
    }

    /// Adds the `value` with the `name`.
    pub fn add_value(&mut self, name: ConfigName, value: ConfigValue) -> Result<(), TreeError> {
        if self.value_with_name(&name).is_some() {
            return Err(TreeError::DuplicateConfig { config_name: name });
        }
        self.values.push((name, value));
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn config_values_and_duplicate_rejection() {
        let mut config: Config = Config::default();
        assert!(config.is_empty());
        assert_eq!(config.value_with_name("rust.name"), None);

        let flag: ConfigName = ConfigName::new("rust.copy").unwrap();
        let name: ConfigName = ConfigName::new("rust.name").unwrap();
        config
            .add_value(flag.clone(), ConfigValue::Bool(true))
            .unwrap();
        config
            .add_value(name.clone(), ConfigValue::String("Vec3".to_string()))
            .unwrap();

        assert!(!config.is_empty());
        assert_eq!(
            config
                .value_with_name("rust.copy")
                .and_then(ConfigValue::as_bool),
            Some(true)
        );
        assert_eq!(
            config
                .value_with_name("rust.copy")
                .and_then(ConfigValue::as_str),
            None
        );
        assert_eq!(
            config
                .value_with_name("rust.name")
                .and_then(ConfigValue::as_str),
            Some("Vec3")
        );
        assert_eq!(
            config
                .value_with_name("rust.name")
                .and_then(ConfigValue::as_bool),
            None
        );
        assert_eq!(config.iter().count(), 2);

        assert_eq!(
            config.add_value(flag.clone(), ConfigValue::Bool(false)),
            Err(TreeError::DuplicateConfig { config_name: flag })
        );
    }
}
