use crate::naming::{validate_lowercase_start, validate_name};
use custom_string::custom_string;

custom_string!(
    #[doc = "The name of a module."],
    ModName,
    validate_mod_name
);

/// Validates the `mod_name`.
fn validate_mod_name(mod_name: &str) -> Result<(), &'static str> {
    validate_name(mod_name)?;
    validate_lowercase_start(mod_name, "mod names must start with a lowercase letter")
}
