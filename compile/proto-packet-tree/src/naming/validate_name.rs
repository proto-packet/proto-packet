/// Validates the rules shared by every kind of name.
pub(crate) fn validate_name(name: &str) -> Result<(), &'static str> {
    if name.is_empty() {
        Err("names cannot be empty")
    } else if !name
        .bytes()
        .all(|c: u8| c.is_ascii_alphanumeric() || c == b'_')
    {
        Err("names must only contain: [a-zA-Z0-9_]")
    } else if name.starts_with('_') || name.ends_with('_') {
        Err("names cannot start or end with an underscore")
    } else if name.contains("__") {
        Err("names cannot contain a double underscore")
    } else {
        Ok(())
    }
}

/// Validates that the `name` starts with an ASCII letter.
pub(crate) fn validate_letter_start(name: &str) -> Result<(), &'static str> {
    if name.starts_with(|c: char| c.is_ascii_alphabetic()) {
        Ok(())
    } else {
        Err("names must start with a letter")
    }
}

/// Validates that the `name` starts with a lowercase letter, or fails with the `message`.
pub(crate) fn validate_lowercase_start(
    name: &str,
    message: &'static str,
) -> Result<(), &'static str> {
    if name.starts_with(|c: char| c.is_ascii_lowercase()) {
        Ok(())
    } else {
        Err(message)
    }
}

/// Validates that the `name` starts with an uppercase letter, or fails with the `message`.
pub(crate) fn validate_uppercase_start(
    name: &str,
    message: &'static str,
) -> Result<(), &'static str> {
    if name.starts_with(|c: char| c.is_ascii_uppercase()) {
        Ok(())
    } else {
        Err(message)
    }
}

/// Validates a name of parts separated by `.`, where each part is a name with a lowercase start.
///
/// # Note
/// - An empty name fails with the `empty` message.
/// - A part that doesn't start with a lowercase letter fails with the `lowercase` message.
pub(crate) fn validate_dotted_name(
    name: &str,
    empty: &'static str,
    lowercase: &'static str,
) -> Result<(), &'static str> {
    if name.is_empty() {
        return Err(empty);
    }
    for part in name.split('.') {
        validate_name(part)?;
        validate_lowercase_start(part, lowercase)?;
    }
    Ok(())
}
