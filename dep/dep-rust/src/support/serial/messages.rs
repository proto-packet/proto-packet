use crate::message::UnknownFields;
use crate::serial::{Bytes, Level, Ser, Serial};
use crate::support::{parse_tag, skip_value};
use serde::Deserializer;
use serde::de::{Error, MapAccess, Visitor};
use serde::ser::SerializeMap;

/// Serializes the entry of a field of a message, with its `name` & its `value`.
///
/// # Errors
/// Returns the error of the `map`.
pub fn serialize_entry<M, T>(map: &mut M, name: &str, value: &T) -> Result<(), M::Error>
where
    M: SerializeMap,
    T: Serial,
{
    map.serialize_entry(name, &Ser::new(value))
}

/// Serializes each of the `unknown_fields` of a message to the `map`.
///
/// # Note
/// - A field is the text of its tag number & its encoded bytes.
///
/// # Errors
/// Returns the error of the `map`.
pub fn serialize_unknown_fields<M>(
    map: &mut M,
    unknown_fields: &UnknownFields,
) -> Result<(), M::Error>
where
    M: SerializeMap,
{
    for field in unknown_fields.iter() {
        map.serialize_entry(
            field.tag().to_string().as_str(),
            &Bytes::new(field.value().to_vec()),
        )?;
    }
    Ok(())
}

/// Deserializes a message with the `visitor`, which visits the map of its fields.
///
/// # Note
/// - A message is a level, so it is an error past the most levels.
///
/// # Errors
/// Returns an error if the input isn't a map, or if it has too many levels.
pub fn deserialize_message<'de, V, D>(deserializer: D, visitor: V) -> Result<V::Value, D::Error>
where
    V: Visitor<'de>,
    D: Deserializer<'de>,
{
    let _level: Level = Level::enter()?;
    deserializer.deserialize_map(visitor)
}

/// Adds the next value of the `map` to the `unknown_fields`, as the encoded field with the `key`.
///
/// # Note
/// - A `key` that isn't a tag number is a name the reader doesn't know, so its value is skipped.
/// - So is a key of only digits that isn't a tag number. (ex: `09` or `65536`)
///
/// # Errors
/// Returns an error if the value isn't bytes, or the field was already added.
pub fn add_unknown_field<'de, A>(
    unknown_fields: &mut UnknownFields,
    key: &str,
    map: &mut A,
) -> Result<(), A::Error>
where
    A: MapAccess<'de>,
{
    let Some(tag) = parse_tag(key) else {
        return skip_value(map);
    };
    let bytes: Vec<u8> = map.next_value::<Bytes>()?.into_vec();
    if unknown_fields.add_field(tag.get(), bytes) {
        Ok(())
    } else {
        Err(A::Error::custom(format!("a repeated field `{tag}`")))
    }
}
