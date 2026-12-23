use crate::naming::{validate_lowercase_start, validate_name};
use custom_string::custom_string;

custom_string!(
    #[doc = "The name of a call or a sub-service of a service."],
    CallName,
    validate_call_name
);

/// Validates the `call_name`.
fn validate_call_name(call_name: &str) -> Result<(), &'static str> {
    validate_name(call_name)?;
    validate_lowercase_start(call_name, "call names must start with a lowercase letter")
}
