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
            .map(|(mod_name, _): (&str, &str)| unsafe { ModNameRef::new_unchecked(mod_name) })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config_name;

    #[test]
    fn gets_the_mod_before_the_first_dot() {
        let test_cases: [(&str, Option<&str>); 3] = [
            ("rust.name", Some("rust")),
            ("rust.extra.key", Some("rust")),
            ("plain", None),
        ];
        for (name, expected) in test_cases {
            let name: ConfigName = config_name(name);
            let mod_name: Option<&str> = name
                .mod_name()
                .map(|mod_name: ModNameRef<'_>| mod_name.value());
            assert_eq!(mod_name, expected, "{name}");
        }
    }
}
