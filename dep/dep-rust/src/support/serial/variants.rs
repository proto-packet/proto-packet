use crate::serial::{Bytes, BytesRef, Level, Ser, Serial};
use crate::support::{Key, next_key, parse_tag};
use serde::de::{Error, IgnoredAny, MapAccess, Visitor};
use serde::ser::SerializeMap;
use serde::{Deserializer, Serializer};
use std::num::NonZeroU16;

/// Serializes the case of a variant with the `name` and the `value`.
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

/// Serializes an unrecognized case of a variant with the `tag_number` and the encoded `value`.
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
    map.serialize_entry(tag_number.to_string().as_str(), &BytesRef::new(value))?;
    map.end()
}

/// Serializes a case of a variant without a value, with its `name`.
///
/// # Note
/// - In a text format, the case is its name. (ex: `"None"`)
/// - In a binary format, the case is a map of its name to a unit value, as the other cases are.
///
/// # Errors
/// Returns the error of the `serializer`.
pub fn serialize_empty_case<S>(name: &str, serializer: S) -> Result<S::Ok, S::Error>
where
    S: Serializer,
{
    if serializer.is_human_readable() {
        return serializer.serialize_str(name);
    }
    let mut map: S::SerializeMap = serializer.serialize_map(Some(1))?;
    map.serialize_entry(name, &())?;
    map.end()
}

/// Deserializes a variant with the `visitor`, which visits the map of its case.
///
/// # Note
/// - A variant is a level, so it is an error past the most levels.
/// - In a text format, a case without a value is its name, so the `visitor` visits a string.
///
/// # Errors
/// Returns an error if the input isn't a case of the variant, or if it has too many levels.
pub fn deserialize_variant<'de, V, D>(deserializer: D, visitor: V) -> Result<V::Value, D::Error>
where
    V: Visitor<'de>,
    D: Deserializer<'de>,
{
    let _level: Level = Level::enter()?;
    if deserializer.is_human_readable() {
        deserializer.deserialize_any(visitor)
    } else {
        deserializer.deserialize_map(visitor)
    }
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

/// Gets the tag number and the encoded bytes of the unrecognized case with the `key`.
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
        return Err(unknown_case(key));
    };
    Ok((tag_number, map.next_value::<Bytes>()?.into_vec()))
}

/// Reads the next value of the `map`, which is the unit value of a case without a value.
///
/// # Errors
/// Returns an error if the value isn't a unit value. (ex: `null`)
pub fn next_empty_value<'de, A>(map: &mut A) -> Result<(), A::Error>
where
    A: MapAccess<'de>,
{
    map.next_value::<()>()
}

/// Reads the next value of the `map`, which is the encoded bytes of a case without a value.
///
/// # Note
/// - A case the writer didn't know is the bytes of its value, and a case without a value has none.
///
/// # Errors
/// Returns an error if the value isn't bytes, or if it has any.
pub fn next_encoded_empty_value<'de, A>(map: &mut A) -> Result<(), A::Error>
where
    A: MapAccess<'de>,
{
    match map.next_value::<Bytes>()?.into_vec().len() {
        0 => Ok(()),
        actual => Err(A::Error::custom(crate::Error::TooLong {
            expected: 0,
            actual,
        })),
    }
}

/// Gets the error of a case of a variant with the unknown `name`.
pub fn unknown_case<E>(name: &str) -> E
where
    E: Error,
{
    E::custom(format!("an unknown case `{name}`"))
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
