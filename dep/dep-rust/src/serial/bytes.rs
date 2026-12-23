use crate::serial::{ArrayLen, decode_base64, encode_base64};
use serde::de::{Error, IgnoredAny, SeqAccess, Unexpected, Visitor};
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use std::fmt::Formatter;

/// Bytes, which are base-64 text in a text format and bytes in a binary one.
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

/// Borrowed bytes, which are base-64 text in a text format and bytes in a binary one.
#[must_use]
#[derive(Copy, Clone, Eq, PartialEq, Hash, Debug)]
pub(crate) struct BytesRef<'a> {
    bytes: &'a [u8],
}

impl<'a> BytesRef<'a> {
    //! Construction

    /// Creates the [BytesRef].
    pub(crate) const fn new(bytes: &'a [u8]) -> Self {
        Self { bytes }
    }
}

impl Serialize for BytesRef<'_> {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        serialize_bytes(self.bytes, serializer)
    }
}

impl Bytes {
    //! Deserialization

    /// Deserializes bytes, rejecting lengths other than `expected_len` when set.
    pub(crate) fn deserialize_exact<'de, D>(
        deserializer: D,
        expected_len: Option<usize>,
    ) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        let visitor: BytesVisitor = BytesVisitor { expected_len };
        if deserializer.is_human_readable() {
            deserializer.deserialize_str(visitor)
        } else {
            deserializer.deserialize_byte_buf(visitor)
        }
    }
}

impl<'de> Deserialize<'de> for Bytes {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        Self::deserialize_exact(deserializer, None)
    }
}

/// Serializes the `bytes`, which are base-64 text in a text format and bytes in a binary one.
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
struct BytesVisitor {
    expected_len: Option<usize>,
}

impl<'de> Visitor<'de> for BytesVisitor {
    type Value = Bytes;

    fn expecting(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        f.write_str("bytes, as base-64 text")
    }

    fn visit_str<E>(self, text: &str) -> Result<Self::Value, E>
    where
        E: Error,
    {
        if let Some(expected) = self.expected_len {
            let Some(expected_text) = expected.div_ceil(3).checked_mul(4) else {
                return Err(E::invalid_length(0, &ArrayLen::new(expected)));
            };
            let raw: &[u8] = text.as_bytes();
            if !raw.len().is_multiple_of(4) {
                return Err(E::invalid_value(Unexpected::Str(text), &self));
            }
            if raw.len() != expected_text {
                let padding: usize = raw
                    .iter()
                    .rev()
                    .take(2)
                    .take_while(|c: &&u8| **c == b'=')
                    .count();
                let actual: usize = (raw.len() / 4) * 3 - padding;
                return Err(E::invalid_length(actual, &ArrayLen::new(expected)));
            }
        }
        let bytes: Vec<u8> =
            decode_base64(text).ok_or_else(|| E::invalid_value(Unexpected::Str(text), &self))?;
        if let Some(expected) = self.expected_len
            && bytes.len() != expected
        {
            return Err(E::invalid_length(bytes.len(), &ArrayLen::new(expected)));
        }
        Ok(Bytes::new(bytes))
    }

    fn visit_bytes<E>(self, bytes: &[u8]) -> Result<Self::Value, E>
    where
        E: Error,
    {
        if let Some(expected) = self.expected_len
            && bytes.len() != expected
        {
            return Err(E::invalid_length(bytes.len(), &ArrayLen::new(expected)));
        }
        Ok(Bytes::new(bytes.to_vec()))
    }

    fn visit_byte_buf<E>(self, bytes: Vec<u8>) -> Result<Self::Value, E>
    where
        E: Error,
    {
        if let Some(expected) = self.expected_len
            && bytes.len() != expected
        {
            return Err(E::invalid_length(bytes.len(), &ArrayLen::new(expected)));
        }
        Ok(Bytes::new(bytes))
    }

    fn visit_seq<A>(self, mut seq: A) -> Result<Self::Value, A::Error>
    where
        A: SeqAccess<'de>,
    {
        match self.expected_len {
            Some(expected) => {
                let cap: usize = seq.size_hint().unwrap_or(0).min(expected).min(4096);
                let mut bytes: Vec<u8> = Vec::with_capacity(cap);
                while bytes.len() < expected {
                    let Some(byte) = seq.next_element::<u8>()? else {
                        return Err(A::Error::invalid_length(
                            bytes.len(),
                            &ArrayLen::new(expected),
                        ));
                    };
                    bytes.push(byte);
                }
                if seq.next_element::<IgnoredAny>()?.is_some() {
                    return Err(A::Error::invalid_length(
                        expected + 1,
                        &ArrayLen::new(expected),
                    ));
                }
                Ok(Bytes::new(bytes))
            }
            None => {
                let mut bytes: Vec<u8> = Vec::with_capacity(seq.size_hint().unwrap_or(0).min(4096));
                while let Some(byte) = seq.next_element::<u8>()? {
                    bytes.push(byte);
                }
                Ok(Bytes::new(bytes))
            }
        }
    }
}
