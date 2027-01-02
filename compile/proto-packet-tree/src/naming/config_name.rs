use crate::ModNameRef;
use crate::naming::validate_dotted_name;
use custom_string::custom_string;

custom_string!(
    #[doc = "The name of a config value. (ex: `rust.name`)"],
    ConfigName,
    validate_config_name
);

/// Validates the `config_name`.
fn validate_config_name(config_name: &str) -> Result<(), &'static str> {
    validate_dotted_name(
        config_name,
        "config names cannot be empty",
        "config name parts must start with a lowercase letter",
    )
}

impl ConfigName {
    //! Properties

    /// Gets the name of the mod. (ex: `rust` for `rust.name`)
    #[must_use]
    pub fn mod_name(&self) -> Option<ModNameRef<'_>> {
        self.to_ref().mod_name()
    }
}

impl<'a> ConfigNameRef<'a> {
    //! Properties

    /// Gets the name of the mod. (ex: `rust` for `rust.name`)
    #[must_use]
    pub fn mod_name(self) -> Option<ModNameRef<'a>> {
        self.value
            .split_once('.')
            .map(|(mod_name, _): (&str, &str)| {
                // SAFETY: Each dot-separated part of a `ConfigName` is validated as a `ModName`.
                unsafe { ModNameRef::new_unchecked(mod_name) }
            })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mod_name_matches_owned_and_ref() {
        let qualified: ConfigName = ConfigName::new("rust.name").unwrap();
        assert_eq!(qualified.mod_name(), Some(ModNameRef::new("rust").unwrap()));
        assert_eq!(
            qualified.to_ref().mod_name(),
            Some(ModNameRef::new("rust").unwrap())
        );

        let plain: ConfigName = ConfigName::new("plain").unwrap();
        assert_eq!(plain.mod_name(), None);
        assert_eq!(plain.to_ref().mod_name(), None);

        let nested: ConfigName = ConfigName::new("rust.extra.key").unwrap();
        assert_eq!(nested.mod_name(), Some(ModNameRef::new("rust").unwrap()));
        assert_eq!(
            nested.to_ref().mod_name(),
            Some(ModNameRef::new("rust").unwrap())
        );
    }
}
