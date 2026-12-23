use crate::io::{Element, encode_to_vec};
use crate::message::UnknownFields;
use crate::serial::{Bytes, BytesRef, Level, Ser, Serial, serialize_bytes};
use crate::support::{decode_encoded, parse_tag, skip_value};
use serde::de::{Error, MapAccess, Visitor};
use serde::ser::{Error as _, SerializeMap};
use serde::{Deserialize, Deserializer, Serializer};

/// Serializes the entry of a field of a message, with its `name` and its `value`.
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
/// - A field is the text of its tag number and its encoded bytes.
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
            &BytesRef::new(field.value()),
        )?;
    }
    Ok(())
}

/// Serializes the `message` as its encoded bytes, which is a message in a binary format.
///
/// # Note
/// - A binary format can't skip a field it doesn't know. (ex: postcard)
/// - So a message is its encoding there, which keeps the fields a reader doesn't know.
///
/// # Errors
/// Returns an error if the `message` can't be encoded, or the error of the `serializer`.
pub fn serialize_encoded_message<T, S>(message: &T, serializer: S) -> Result<S::Ok, S::Error>
where
    T: Element,
    S: Serializer,
{
    let bytes: Vec<u8> = encode_to_vec(message).map_err(S::Error::custom)?;
    serialize_bytes(bytes.as_slice(), serializer)
}

/// Deserializes a message with the `visitor`, which visits the map of its fields.
///
/// # Note
/// - A message is a level, so it is an error past the most levels.
/// - In a binary format, a message is its encoded bytes. (see [serialize_encoded_message])
///
/// # Errors
/// - The input isn't a map, or bytes in a binary format.
/// - The message is invalid, or has too many levels.
pub fn deserialize_message<'de, V, D>(deserializer: D, visitor: V) -> Result<V::Value, D::Error>
where
    V: Visitor<'de>,
    V::Value: Element,
    D: Deserializer<'de>,
{
    if !deserializer.is_human_readable() {
        return decode_encoded(Bytes::deserialize(deserializer)?.into_vec().as_slice());
    }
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
    unknown_fields
        .push_field(tag.get(), bytes)
        .map_err(|repeated: u16| A::Error::custom(format!("a repeated field `{repeated}`")))
}

/// Sorts the `unknown_fields` by tag number and rejects repeated tags.
///
/// # Errors
/// Returns an error if any unknown field tag was repeated.
pub fn finish_unknown_fields<E>(unknown_fields: &mut UnknownFields) -> Result<(), E>
where
    E: Error,
{
    unknown_fields
        .finish_fields()
        .map_err(|repeated: u16| E::custom(format!("a repeated field `{repeated}`")))
}
