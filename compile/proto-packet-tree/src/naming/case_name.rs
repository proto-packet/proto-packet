use crate::naming::{validate_name, validate_uppercase_start};
use custom_string::custom_string;

custom_string!(
    #[doc = "The name of an enum or a variant case."],
    CaseName,
    validate_case_name
);

/// Validates the `case_name`.
fn validate_case_name(case_name: &str) -> Result<(), &'static str> {
    validate_name(case_name)?;
    validate_uppercase_start(case_name, "case names must start with an uppercase letter")
}
