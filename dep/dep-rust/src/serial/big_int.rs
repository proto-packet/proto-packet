use crate::serial::{Bytes, Serial, serialize_bytes};
use crate::types::BigInt;
use serde::de::{Error, Unexpected, Visitor};
use serde::{Deserialize, Deserializer, Serializer, ser};
use std::fmt::Formatter;

impl BigInt {
    //! Constants

    /// The most digits of an integer in a text format.
    ///
    /// # Note
    /// - A longer one takes so long to convert that it blocks a server.
    const MAX_TEXT_DIGITS: usize = 4_300;

    /// The most bytes of an integer of [Self::MAX_TEXT_DIGITS] digits.
    const MAX_TEXT_BYTES: usize = 1_786;
}

/// A `bigint` is its decimal text in a text format and its encoding in a binary one.
///
/// # Note
/// - The text is an optional `-` and digits, with no leading zero. (ex: `"-129"`)
/// - An integer of more than 4,300 digits has no text.
/// - An integer number is read too.
/// - A `bigint` can be the key of a map in a text format.
impl Serial for BigInt {
    const IS_TEXT_KEY: bool = true;

    fn serialize_serial<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        if serializer.is_human_readable() {
            let text: String = self
                .to_limited_text()
                .ok_or_else(|| ser::Error::custom("a bigint with too many digits"))?;
            serializer.serialize_str(text.as_str())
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

impl BigInt {
    //! Limited Text

    /// Gets the decimal text, unless it has too many digits for a text format.
    fn to_limited_text(&self) -> Option<String> {
        if self.as_bytes().len() > Self::MAX_TEXT_BYTES {
            return None;
        }
        let text: String = self.to_string();
        let digits: usize = text.len() - usize::from(self.is_negative());
        (digits <= Self::MAX_TEXT_DIGITS).then_some(text)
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
        let digits: &str = text.strip_prefix('-').unwrap_or(text);
        if digits.trim_start_matches('0').len() > BigInt::MAX_TEXT_DIGITS {
            return Err(E::custom("a bigint with too many digits"));
        }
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
