use crate::{ModName, ModNameRef};
use custom_string::{ValidationError, custom_string};

custom_string!(
    #[doc = "The name of an option. (ex: `deprecated` or `rust.name`)"],
    OptionName,
    validate_option_name
);

/// Validates the `option_name`.
fn validate_option_name(option_name: &str) -> Result<(), &'static str> {
    for name in option_name.split('.') {
        ModName::validate(name).map_err(ValidationError::message)?;
    }
    Ok(())
}

impl OptionName {
    //! Properties

    /// Gets the name of the mod. (ex: `rust` for `rust.name`)
    #[must_use]
    pub fn mod_name(&self) -> Option<ModNameRef<'_>> {
        self.value
            .split_once('.')
            .map(|(mod_name, _): (&str, &str)| unsafe { ModNameRef::new_unchecked(mod_name) })
    }
}
