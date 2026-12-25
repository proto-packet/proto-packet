use crate::json::ValueSeed;
use proto_packet_tree::TypeTag;
use serde::Deserializer;
use serde::de::{DeserializeSeed, Error, IgnoredAny, SeqAccess, Visitor};
use std::fmt::Formatter;

/// Reads an optional value from its JSON.
///
/// # Note
/// - An absent value is `null`.
/// - A value of an optional type is an array of zero or one values.
#[must_use]
#[derive(Copy, Clone)]
pub(crate) struct OptionSeed<'a> {
    pub base: ValueSeed<'a>,
}

impl<'de> DeserializeSeed<'de> for OptionSeed<'_> {
    type Value = Option<Vec<u8>>;

    fn deserialize<D>(self, deserializer: D) -> Result<Self::Value, D::Error>
    where
        D: Deserializer<'de>,
    {
        if matches!(self.base.type_tag, TypeTag::Option { .. }) {
            deserializer.deserialize_seq(self)
        } else {
            deserializer.deserialize_option(self)
        }
    }
}

impl<'de> Visitor<'de> for OptionSeed<'_> {
    type Value = Option<Vec<u8>>;

    fn expecting(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        f.write_str("an optional value")
    }

    fn visit_none<E>(self) -> Result<Self::Value, E>
    where
        E: serde::de::Error,
    {
        Ok(None)
    }

    fn visit_unit<E>(self) -> Result<Self::Value, E>
    where
        E: serde::de::Error,
    {
        Ok(None)
    }

    fn visit_some<D>(self, deserializer: D) -> Result<Self::Value, D::Error>
    where
        D: Deserializer<'de>,
    {
        self.base.deserialize(deserializer).map(Some)
    }

    fn visit_seq<A>(self, mut seq: A) -> Result<Self::Value, A::Error>
    where
        A: SeqAccess<'de>,
    {
        let Some(value) = seq.next_element_seed(self.base)? else {
            return Ok(None);
        };
        if seq.next_element::<IgnoredAny>()?.is_some() {
            return Err(A::Error::invalid_length(2, &"zero or one values"));
        }
        Ok(Some(value))
    }
}
