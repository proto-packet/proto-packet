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
