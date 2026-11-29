use crate::{OptionName, OptionValue, TreeError};

/// The options of an element.
///
/// # Contract
/// - No two options have the same name.
#[must_use]
#[derive(Clone, Eq, PartialEq, Hash, Debug, Default)]
pub struct Options {
    options: Vec<(OptionName, OptionValue)>,
}

impl Options {
    //! Options

    /// Gets the name & the value of each option.
    pub fn iter(&self) -> impl Iterator<Item = (&OptionName, &OptionValue)> {
        self.options
            .iter()
            .map(|(name, value): &(OptionName, OptionValue)| (name, value))
    }

    /// Gets the value of the option with the `name`.
    #[must_use]
    pub fn option_value(&self, name: &str) -> Option<&OptionValue> {
        self.iter()
            .find(|(option_name, _): &(&OptionName, &OptionValue)| *option_name == name)
            .map(|(_, value): (&OptionName, &OptionValue)| value)
    }

    /// Checks if there are no options.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.options.is_empty()
    }

    /// Adds the option with the `name` & the `value`.
    pub fn add_option(&mut self, name: OptionName, value: OptionValue) -> Result<(), TreeError> {
        if self.option_value(&name).is_some() {
            return Err(TreeError::DuplicateOption { option_name: name });
        }
        self.options.push((name, value));
        Ok(())
    }
}
