use crate::naming::{validate_lowercase_start, validate_name};
use custom_string::custom_string;

custom_string!(
    #[doc = "The name of a field."],
    FieldName,
    validate_field_name
);

/// Validates the `field_name`.
fn validate_field_name(field_name: &str) -> Result<(), &'static str> {
    validate_name(field_name)?;
    validate_lowercase_start(field_name, "field names must start with a lowercase letter")
}
