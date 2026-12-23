use crate::serial::{Bytes, Serial, serialize_bytes};
use crate::types::BigInt;
use serde::de::{Error, Unexpected, Visitor};
use serde::{Deserialize, Deserializer, Serializer};
use std::fmt::Formatter;

/// A `bigint` is its decimal text in a text format and its encoding in a binary one.
///
/// # Note
/// - The text is an optional `-` and digits, with no leading zero. (ex: `"-129"`)
/// - An integer number is read too.
/// - A `bigint` can be the key of a map in a text format.
impl Serial for BigInt {
    const IS_TEXT_KEY: bool = true;

    fn serialize_serial<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        if serializer.is_human_readable() {
            serializer.collect_str(self)
        } else {
            serialize_bytes(self.as_bytes(), serializer)
        }
    }

    fn deserialize_serial<'de, D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        if deserializer.is_human_readable() {
            deserializer.deserialize_any(BigIntVisitor)
        } else {
            let bytes: Vec<u8> = Bytes::deserialize(deserializer)?.into_vec();
            BigInt::from_bytes(bytes).map_err(D::Error::custom)
        }
    }
}

/// The visitor of a `bigint` that is text or an integer number.
#[must_use]
#[derive(Copy, Clone, Debug)]
struct BigIntVisitor;

impl<'de> Visitor<'de> for BigIntVisitor {
    type Value = BigInt;

    fn expecting(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        f.write_str("the decimal text of an integer")
    }

    fn visit_str<E>(self, text: &str) -> Result<Self::Value, E>
    where
        E: Error,
    {
        BigInt::from_text(text).ok_or_else(|| E::invalid_value(Unexpected::Str(text), &self))
    }

    fn visit_u64<E>(self, value: u64) -> Result<Self::Value, E>
    where
        E: Error,
    {
        Ok(BigInt::from(value))
    }

    fn visit_i64<E>(self, value: i64) -> Result<Self::Value, E>
    where
        E: Error,
    {
        Ok(BigInt::from(value))
    }

    fn visit_u128<E>(self, value: u128) -> Result<Self::Value, E>
    where
        E: Error,
    {
        Ok(BigInt::from(value))
    }

    fn visit_i128<E>(self, value: i128) -> Result<Self::Value, E>
    where
        E: Error,
    {
        Ok(BigInt::from(value))
    }
}
