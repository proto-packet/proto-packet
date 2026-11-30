use crate::naming::{validate_name, validate_uppercase_start};
use custom_string::custom_string;

custom_string!(
    #[doc = "The name of a type."],
    TypeName,
    validate_type_name
);

/// Validates the `type_name`.
fn validate_type_name(type_name: &str) -> Result<(), &'static str> {
    validate_name(type_name)?;
    validate_uppercase_start(type_name, "type names must start with an uppercase letter")
}
