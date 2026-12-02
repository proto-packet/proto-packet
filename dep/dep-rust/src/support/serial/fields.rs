use crate::io::Element;
use crate::serial::{Bytes, De, Level, Serial};
use crate::support::Key;
use serde::de::{Error, IgnoredAny, MapAccess};
use std::num::NonZeroU16;

/// Gets the tag number of the `key` of a field or a case, which is only digits.
///
/// Returns `None` when the `key` isn't a tag number.
///
/// # Note
/// - A name starts with a letter, so a tag number is never a name.
/// - A tag number is from 1 to 65,535, with no leading zeros.
#[must_use]
pub fn parse_tag(key: &str) -> Option<NonZeroU16> {
    if key.starts_with('0') || !key.bytes().all(|c: u8| c.is_ascii_digit()) {
        return None;
    }
    key.parse::<NonZeroU16>().ok()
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
/// - A field or a case the writer didn't know is the bytes of its value.
/// - The bytes have the levels that are left below the values being read.
///
/// # Errors
/// Returns an error if the value isn't bytes, or the bytes aren't a valid encoding.
pub fn next_encoded_value<'de, T, A>(map: &mut A) -> Result<T, A::Error>
where
    T: Element,
    A: MapAccess<'de>,
{
    decode_encoded(map.next_value::<Bytes>()?.into_vec().as_slice())
}

/// Decodes the encoded `bytes` of a value of the type `T`, with the levels that are left.
///
/// # Errors
/// Returns an error if the `bytes` aren't a valid encoding, or need more levels than are left.
pub(crate) fn decode_encoded<T, E>(bytes: &[u8]) -> Result<T, E>
where
    T: Element,
    E: Error,
{
    T::validate_nested_element(bytes, Level::left()).map_err(E::custom)?;
    Ok(T::decode_element(unsafe {
        T::read_element_unchecked(bytes)
    }))
}

/// Reads the next value of the `map` as the encoded bytes of a value of the type `T` in a `Box`.
///
/// # Note
/// - An array is decoded straight into its `Box`, so a large one can't overflow the stack.
///
/// # Errors
/// Returns an error if the value isn't bytes, or the bytes aren't a valid encoding.
pub fn next_encoded_boxed_value<'de, T, A>(map: &mut A) -> Result<Box<T>, A::Error>
where
    T: Element,
    A: MapAccess<'de>,
{
    let bytes: Vec<u8> = map.next_value::<Bytes>()?.into_vec();
    T::validate_nested_element(bytes.as_slice(), Level::left()).map_err(A::Error::custom)?;
    Ok(T::decode_element_boxed(unsafe {
        T::read_element_unchecked(bytes.as_slice())
    }))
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
