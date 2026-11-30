use crate::io::Element;
use crate::message::UnknownFields;
use crate::serial::{Bytes, De, Key, Ser, Serial};
use serde::de::{Error, Expected, IgnoredAny, MapAccess, SeqAccess};
use serde::ser::SerializeMap;
use std::num::NonZeroU16;

/// Gets the tag number of the `key` of a field or a case, which is only digits.
///
/// Returns `None` when the `key` isn't a tag number.
///
/// # Note
/// - A name starts with a letter, so a key of only digits is a tag number.
/// - A tag number is from 1 to 65,535, with no leading zeros.
#[must_use]
pub fn parse_tag(key: &str) -> Option<NonZeroU16> {
    if key.starts_with('0') || !key.bytes().all(|c: u8| c.is_ascii_digit()) {
        return None;
    }
    key.parse::<NonZeroU16>().ok()
}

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

/// Serializes each of the `unknown_fields` of a message to the `map`, as the text of its tag
/// number & its encoded bytes.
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

/// Gets the next key of the `map`.
///
/// # Errors
/// Returns an error if the key isn't text.
pub fn next_key<'de, A>(map: &mut A) -> Result<Option<Key<'de>>, A::Error>
where
    A: MapAccess<'de>,
{
    map.next_key::<Key<'de>>()
}

/// Gets the next value of the `map`.
///
/// # Errors
/// Returns an error if the value isn't of the type.
pub fn next_value<'de, T, A>(map: &mut A) -> Result<T, A::Error>
where
    T: Serial,
    A: MapAccess<'de>,
{
    map.next_value::<De<T>>().map(De::into_value)
}

/// Gets the next value of the `map`, which is the encoded bytes of a value of the type.
///
/// # Note
/// - A field or a case is encoded when the writer didn't know it, so it is the bytes of its
///   value.
///
/// # Errors
/// Returns an error if the value isn't bytes, or the bytes aren't a valid encoding.
pub fn next_encoded_value<'de, T, A>(map: &mut A) -> Result<T, A::Error>
where
    T: Element,
    A: MapAccess<'de>,
{
    let bytes: Vec<u8> = map.next_value::<Bytes>()?.into_vec();
    match T::validate_element(bytes.as_slice()) {
        Ok(()) => Ok(T::decode_element(unsafe {
            T::read_element_unchecked(bytes.as_slice())
        })),
        Err(error) => Err(A::Error::custom(error)),
    }
}

/// Skips the next value of the `map`, which is the value of a field the reader doesn't know.
///
/// # Errors
/// Returns an error if the value can't be read.
pub fn skip_value<'de, A>(map: &mut A) -> Result<(), A::Error>
where
    A: MapAccess<'de>,
{
    map.next_value::<IgnoredAny>().map(|_| ())
}

/// Gets the next element of the `seq`, which is the field at the `index` of a struct.
///
/// # Errors
/// Returns an error if there is no element, or it isn't of the type.
pub fn next_element<'de, T, A>(
    seq: &mut A,
    index: usize,
    expected: &dyn Expected,
) -> Result<T, A::Error>
where
    T: Serial,
    A: SeqAccess<'de>,
{
    match seq.next_element::<De<T>>()? {
        Some(value) => Ok(value.into_value()),
        None => Err(A::Error::invalid_length(index, expected)),
    }
}

/// Sets the `slot` of the field with the `name` to the `value`. An absent `value` leaves the
/// `slot` as it is.
///
/// # Errors
/// Returns an error if the field was already set.
pub fn set_field<T, E>(slot: &mut Option<T>, value: Option<T>, name: &'static str) -> Result<(), E>
where
    E: Error,
{
    if let Some(value) = value {
        if slot.is_some() {
            return Err(E::duplicate_field(name));
        }
        *slot = Some(value);
    }
    Ok(())
}

/// Gets the value of the required field with the `name` from its `slot`.
///
/// # Errors
/// Returns an error if the field wasn't set.
pub fn required_field<T, E>(slot: Option<T>, name: &'static str) -> Result<T, E>
where
    E: Error,
{
    slot.ok_or_else(|| E::missing_field(name))
}

/// Adds the next value of the `map` to the `unknown_fields` of a message, as the encoded bytes
/// of the field with the `key`. A `key` that isn't a tag number is a name the reader doesn't
/// know, so its value is skipped.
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
    if unknown_fields.insert(tag.get(), bytes) {
        Ok(())
    } else {
        Err(A::Error::custom(format!("a repeated field `{tag}`")))
    }
}
