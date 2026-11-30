use crate::serial::{decode_base64, encode_base64};
use serde::de::{Error, SeqAccess, Unexpected, Visitor};
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use std::fmt::Formatter;

/// Bytes, which are base-64 text in a text format & bytes in a binary one.
#[must_use]
#[derive(Clone, Eq, PartialEq, Hash, Debug, Default)]
pub(crate) struct Bytes {
    bytes: Vec<u8>,
}

impl Bytes {
    //! Construction

    /// Creates the [Bytes].
    pub(crate) const fn new(bytes: Vec<u8>) -> Self {
        Self { bytes }
    }
}

impl Bytes {
    //! Conversions

    /// Converts the [Bytes] to its bytes.
    pub(crate) fn into_vec(self) -> Vec<u8> {
        self.bytes
    }
}

impl Serialize for Bytes {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        serialize_bytes(self.bytes.as_slice(), serializer)
    }
}

impl<'de> Deserialize<'de> for Bytes {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        if deserializer.is_human_readable() {
            deserializer.deserialize_str(BytesVisitor)
        } else {
            deserializer.deserialize_byte_buf(BytesVisitor)
        }
    }
}

/// Serializes the `bytes`, which are base-64 text in a text format & bytes in a binary one.
pub(crate) fn serialize_bytes<S>(bytes: &[u8], serializer: S) -> Result<S::Ok, S::Error>
where
    S: Serializer,
{
    if serializer.is_human_readable() {
        serializer.serialize_str(encode_base64(bytes).as_str())
    } else {
        serializer.serialize_bytes(bytes)
    }
}

/// The visitor of [Bytes], as base-64 text or as bytes.
#[must_use]
#[derive(Copy, Clone, Debug)]
struct BytesVisitor;

impl<'de> Visitor<'de> for BytesVisitor {
    type Value = Bytes;

    fn expecting(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        f.write_str("bytes, as base-64 text")
    }

    fn visit_str<E>(self, text: &str) -> Result<Self::Value, E>
    where
        E: Error,
    {
        decode_base64(text)
            .map(Bytes::new)
            .ok_or_else(|| E::invalid_value(Unexpected::Str(text), &self))
    }

    fn visit_bytes<E>(self, bytes: &[u8]) -> Result<Self::Value, E>
    where
        E: Error,
    {
        Ok(Bytes::new(bytes.to_vec()))
    }

    fn visit_byte_buf<E>(self, bytes: Vec<u8>) -> Result<Self::Value, E>
    where
        E: Error,
    {
        Ok(Bytes::new(bytes))
    }

    fn visit_seq<A>(self, mut seq: A) -> Result<Self::Value, A::Error>
    where
        A: SeqAccess<'de>,
    {
        let mut bytes: Vec<u8> = Vec::default();
        while let Some(byte) = seq.next_element::<u8>()? {
            bytes.push(byte);
        }
        Ok(Bytes::new(bytes))
    }
}
