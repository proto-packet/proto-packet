use crate::json::ValueSeed;
use serde::Deserializer;
use serde::de::{DeserializeSeed, Error, SeqAccess, Visitor};
use std::fmt::Formatter;

/// The bytes of the key and the value of an entry of a map.
pub(crate) type Entry = (Vec<u8>, Vec<u8>);

/// Reads an entry of a map from its JSON, which is an array of its key and its value.
#[must_use]
#[derive(Copy, Clone)]
pub(crate) struct PairSeed<'a> {
    pub key: ValueSeed<'a>,
    pub value: ValueSeed<'a>,
}

impl<'de> DeserializeSeed<'de> for PairSeed<'_> {
    type Value = Entry;

    fn deserialize<D>(self, deserializer: D) -> Result<Self::Value, D::Error>
    where
        D: Deserializer<'de>,
    {
        deserializer.deserialize_tuple(2, self)
    }
}

impl<'de> Visitor<'de> for PairSeed<'_> {
    type Value = Entry;

    fn expecting(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        f.write_str("a key and its value")
    }

    fn visit_seq<A>(self, mut seq: A) -> Result<Self::Value, A::Error>
    where
        A: SeqAccess<'de>,
    {
        let key: Vec<u8> = seq
            .next_element_seed(self.key)?
            .ok_or_else(|| A::Error::invalid_length(0, &self))?;
        let value: Vec<u8> = seq
            .next_element_seed(self.value)?
            .ok_or_else(|| A::Error::invalid_length(1, &self))?;
        Ok((key, value))
    }
}
