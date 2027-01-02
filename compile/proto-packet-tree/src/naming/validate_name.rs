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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        CallName, CaseName, ConfigName, FieldName, ModName, ModPath, QualifiedName, TypeName,
    };

    #[test]
    fn shared_name_validation_edge_cases() {
        for invalid in ["", "_a", "a_", "a__b", "a-b", "a b", "a.b", "é"] {
            assert!(validate_name(invalid).is_err(), "{invalid:?}");
        }
        for valid in ["a", "A", "a1", "a_b", "A_1_b", "1a"] {
            assert!(validate_name(valid).is_ok(), "{valid:?}");
        }
        assert!(validate_letter_start("a").is_ok());
        assert!(validate_letter_start("A").is_ok());
        assert!(validate_letter_start("1a").is_err());
        assert!(validate_letter_start("").is_err());
    }

    #[test]
    fn lowercase_and_uppercase_name_types() {
        for valid in ["a", "a_b", "foo1_Bar2"] {
            assert!(CallName::new(valid).is_ok(), "{valid:?}");
            assert!(FieldName::new(valid).is_ok(), "{valid:?}");
            assert!(ModName::new(valid).is_ok(), "{valid:?}");
        }
        for invalid in ["", "Foo", "1a", "_a", "a_", "a__b", "a-b", "a.b"] {
            assert!(CallName::new(invalid).is_err(), "{invalid:?}");
            assert!(FieldName::new(invalid).is_err(), "{invalid:?}");
            assert!(ModName::new(invalid).is_err(), "{invalid:?}");
        }

        for valid in ["A", "Foo", "Foo_1_bar"] {
            assert!(CaseName::new(valid).is_ok(), "{valid:?}");
            assert!(TypeName::new(valid).is_ok(), "{valid:?}");
        }
        for invalid in ["", "foo", "1A", "_A", "A_", "A__B", "A-B", "A.B"] {
            assert!(CaseName::new(invalid).is_err(), "{invalid:?}");
            assert!(TypeName::new(invalid).is_err(), "{invalid:?}");
        }
    }

    #[test]
    fn dotted_and_qualified_name_edge_cases() {
        for valid in ["a", "a.b", "a.b_1.c2"] {
            assert!(ConfigName::new(valid).is_ok(), "{valid:?}");
            assert!(ModPath::new(valid).is_ok(), "{valid:?}");
        }
        for invalid in [
            "", ".a", "a.", "a..b", "A", "a.B", "1a", "a.1b", "_a", "a._b", "a_", "a.b_", "a__b",
            "a.b__c",
        ] {
            assert!(ConfigName::new(invalid).is_err(), "{invalid:?}");
            assert!(ModPath::new(invalid).is_err(), "{invalid:?}");
        }

        for valid in ["Foo", "a.Foo", "a.b.c.Foo_1"] {
            assert!(QualifiedName::new(valid).is_ok(), "{valid:?}");
        }
        for invalid in [
            "",
            ".Foo",
            "Foo.",
            "a..Foo",
            "a.B.C",
            "a.foo",
            "A.Foo",
            "_a",
            "a_",
            "a__b",
            "1a",
            "_a.Foo",
            "a._Foo",
            "a.Foo_",
            "a.Foo__Bar",
            "a.1Foo",
        ] {
            assert!(QualifiedName::new(invalid).is_err(), "{invalid:?}");
        }
    }
}
