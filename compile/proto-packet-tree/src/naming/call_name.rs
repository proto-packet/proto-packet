use crate::naming::validate_name;
use custom_string::custom_string;

custom_string!(
    #[doc = "The name of a call of a service."],
    CallName,
    validate_call_name
);

/// Validates the `call_name`.
fn validate_call_name(call_name: &str) -> Result<(), &'static str> {
    validate_name(call_name)?;
    if !call_name.starts_with(|c: char| c.is_ascii_lowercase()) {
        Err("call names must start with a lowercase letter")
    } else {
        Ok(())
    }
}
