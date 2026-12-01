use crate::serial::{Bytes, Level, Ser, Serial};
use crate::support::{Key, next_key, parse_tag};
use crate::types::Enum;
use serde::de::{Error, IgnoredAny, MapAccess, Unexpected, Visitor};
use serde::ser::SerializeMap;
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

/// Deserializes a case of an enum with the `cases`, which are the names & the cases.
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

/// Serializes the case of a variant with the `name` & the `value`.
///
/// # Note
/// - A case is a map of its name to its value. (ex: `{"Circle": 5}`)
///
/// # Errors
/// Returns the error of the `serializer`.
pub fn serialize_case<T, S>(name: &str, value: &T, serializer: S) -> Result<S::Ok, S::Error>
where
    T: Serial,
    S: Serializer,
{
    let mut map: S::SerializeMap = serializer.serialize_map(Some(1))?;
    map.serialize_entry(name, &Ser::new(value))?;
    map.end()
}

/// Serializes an unrecognized case of a variant with the `tag_number` & the encoded `value`.
///
/// # Note
/// - The case is a map of the text of its tag number to its bytes. (ex: `{"7": "AQID"}`)
///
/// # Errors
/// Returns the error of the `serializer`.
pub fn serialize_unrecognized_case<S>(
    tag_number: NonZeroU16,
    value: &[u8],
    serializer: S,
) -> Result<S::Ok, S::Error>
where
    S: Serializer,
{
    let mut map: S::SerializeMap = serializer.serialize_map(Some(1))?;
    map.serialize_entry(tag_number.to_string().as_str(), &Bytes::new(value.to_vec()))?;
    map.end()
}

/// Deserializes a variant with the `visitor`, which visits the map of its case.
///
/// # Note
/// - A variant is a level, so it is an error past the most levels.
///
/// # Errors
/// Returns an error if the input isn't a map, or if it has too many levels.
pub fn deserialize_variant<'de, V, D>(deserializer: D, visitor: V) -> Result<V::Value, D::Error>
where
    V: Visitor<'de>,
    D: Deserializer<'de>,
{
    let _level: Level = Level::enter()?;
    deserializer.deserialize_map(visitor)
}

/// Gets the key of the case of a variant, which is the only key of the `map`.
///
/// # Errors
/// Returns an error if the `map` is empty.
pub fn case_key<'de, A>(map: &mut A) -> Result<Key<'de>, A::Error>
where
    A: MapAccess<'de>,
{
    next_key(map)?.ok_or_else(|| A::Error::custom("a variant without a case"))
}

/// Gets the tag number & the encoded bytes of the unrecognized case with the `key`.
///
/// # Errors
/// Returns an error if the `key` isn't a tag number, or the value isn't bytes.
pub fn next_unrecognized_case<'de, A>(
    key: &str,
    map: &mut A,
) -> Result<(NonZeroU16, Vec<u8>), A::Error>
where
    A: MapAccess<'de>,
{
    let Some(tag_number) = parse_tag(key) else {
        return Err(A::Error::custom(format!("an unknown case `{key}`")));
    };
    Ok((tag_number, map.next_value::<Bytes>()?.into_vec()))
}

/// Checks that the `map` of the case of a variant has no other key.
///
/// # Errors
/// Returns an error if the `map` has another key.
pub fn end_case<'de, A>(map: &mut A) -> Result<(), A::Error>
where
    A: MapAccess<'de>,
{
    match map.next_key::<IgnoredAny>()? {
        Some(_) => Err(A::Error::custom("a variant with more than one case")),
        None => Ok(()),
    }
}
