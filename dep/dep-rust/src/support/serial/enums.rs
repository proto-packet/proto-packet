use crate::support::parse_tag;
use crate::types::Enum;
use serde::de::{Error, Unexpected, Visitor};
use serde::{Deserializer, Serializer};
use std::fmt::Formatter;
use std::num::NonZeroU16;

/// Serializes the case of an enum with its `name`, or its tag number if it is unrecognized.
///
/// # Note
/// - In a text format, a case is its name, or its tag number if it is unrecognized.
/// - In a binary format, a case is its tag number.
///
/// # Errors
/// Returns the error of the `serializer`.
pub fn serialize_enum<T, S>(
    case: T,
    name: Option<&'static str>,
    serializer: S,
) -> Result<S::Ok, S::Error>
where
    T: Enum,
    S: Serializer,
{
    match name {
        Some(name) if serializer.is_human_readable() => serializer.serialize_str(name),
        _ => serializer.serialize_u16(case.tag_number().get()),
    }
}

/// Deserializes a case of an enum with the `cases`, which are the names and the cases.
///
/// # Errors
/// Returns an error if the input isn't a name of the `cases` or a tag number.
pub fn deserialize_enum<'de, T, D>(deserializer: D, cases: &[(&str, T)]) -> Result<T, D::Error>
where
    T: Enum,
    D: Deserializer<'de>,
{
    let visitor: EnumVisitor<'_, T> = EnumVisitor { cases };
    if deserializer.is_human_readable() {
        deserializer.deserialize_any(visitor)
    } else {
        deserializer.deserialize_u16(visitor)
    }
}

/// The visitor of a case of an enum, as its name or its tag number.
#[must_use]
#[derive(Copy, Clone, Debug)]
struct EnumVisitor<'a, T> {
    cases: &'a [(&'a str, T)],
}

impl<'de, T> Visitor<'de> for EnumVisitor<'_, T>
where
    T: Enum,
{
    type Value = T;

    fn expecting(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        f.write_str("the name or the tag number of a case")
    }

    fn visit_str<E>(self, text: &str) -> Result<Self::Value, E>
    where
        E: Error,
    {
        if let Some((_, case)) = self.cases.iter().find(|(name, _)| *name == text) {
            return Ok(*case);
        }
        match parse_tag(text) {
            Some(tag) => Ok(T::from_tag_number(tag)),
            None => Err(E::custom(format!("an unknown case `{text}`"))),
        }
    }

    fn visit_u64<E>(self, value: u64) -> Result<Self::Value, E>
    where
        E: Error,
    {
        u16::try_from(value)
            .ok()
            .and_then(NonZeroU16::new)
            .map(T::from_tag_number)
            .ok_or_else(|| E::invalid_value(Unexpected::Unsigned(value), &self))
    }

    fn visit_i64<E>(self, value: i64) -> Result<Self::Value, E>
    where
        E: Error,
    {
        u64::try_from(value)
            .map_err(|_| E::invalid_value(Unexpected::Signed(value), &self))
            .and_then(|value: u64| self.visit_u64(value))
    }
}
