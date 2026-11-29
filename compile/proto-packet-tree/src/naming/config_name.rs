use crate::{ModName, ModNameRef};
use custom_string::{ValidationError, custom_string};

custom_string!(
    #[doc = "The name of a config value. (ex: `deprecated` or `rust.name`)"],
    ConfigName,
    validate_config_name
);

/// Validates the `config_name`.
fn validate_config_name(config_name: &str) -> Result<(), &'static str> {
    for name in config_name.split('.') {
        ModName::validate(name).map_err(ValidationError::message)?;
    }
    Ok(())
}

impl ConfigName {
    //! Properties

    /// Gets the name of the mod. (ex: `rust` for `rust.name`)
    #[must_use]
    pub fn mod_name(&self) -> Option<ModNameRef<'_>> {
        self.value
            .split_once('.')
            .map(|(mod_name, _): (&str, &str)| unsafe { ModNameRef::new_unchecked(mod_name) })
    }
}
