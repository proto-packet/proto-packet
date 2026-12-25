use crate::json::{Entry, OptionSeed};
use crate::{Codec, Fixed, Native, Place, with_native};
use proto_packet::Error;
use proto_packet::io::Element;
use proto_packet::serial::Serial;
use proto_packet::support::parse_tag;
use proto_packet_tree::{FixedType, TypeDec, TypeTag};
use serde::Deserializer;
use serde::de::{DeserializeSeed, Error as _, MapAccess, SeqAccess, Unexpected, Visitor};
use std::cell::RefCell;
use std::fmt::Formatter;
use std::num::NonZeroU16;

/// Reads the bytes of a value from its JSON.
///
/// # Note
/// - The first place that fails is kept, which is the deepest one of an error.
#[must_use]
#[derive(Copy, Clone)]
pub(crate) struct ValueSeed<'a> {
    pub codec: &'a Codec<'a>,
    pub failed: &'a RefCell<Option<String>>,
    pub place: Place<'a>,
    pub type_tag: &'a TypeTag,
    pub levels: usize,
}

impl<'a> ValueSeed<'a> {
    //! Construction

    /// Gets the seed of a value of the `type_tag` at the `place`, which this value holds.
    pub(crate) const fn held<'b>(self, place: Place<'b>, type_tag: &'b TypeTag) -> ValueSeed<'b>
    where
        'a: 'b,
    {
        ValueSeed {
            place,
            type_tag,
            ..self
        }
    }

    /// Gets the seed of the level below this value.
    ///
    /// # Errors
    /// Returns an error if no level is left.
    pub(crate) fn below<E>(self) -> Result<Self, E>
    where
        E: serde::de::Error,
    {
        match self.levels.checked_sub(1) {
            Some(levels) => Ok(Self { levels, ..self }),
            None => Err(E::custom(Error::NestedTooDeep)),
        }
    }
}

impl<'de> DeserializeSeed<'de> for ValueSeed<'_> {
    type Value = Vec<u8>;

    fn deserialize<D>(self, deserializer: D) -> Result<Self::Value, D::Error>
    where
        D: Deserializer<'de>,
    {
        let result: Result<Vec<u8>, D::Error> = match self.type_tag {
            TypeTag::List { base } if self.codec.is_byte(base) => {
                self.read_native::<Vec<u8>, D>(deserializer)
            }
            TypeTag::Array { len, base } if self.codec.is_byte(base) => {
                self.read_byte_array(deserializer, len.get() as usize)
            }
            TypeTag::Option { base } => OptionSeed {
                base: self.held(self.place, base),
            }
            .deserialize(deserializer)
            .and_then(|value: Option<Vec<u8>>| {
                self.codec
                    .join_option(base, value)
                    .map_err(D::Error::custom)
            }),
            _ => with_native!(
                self.type_tag,
                T => self.read_native::<T, D>(deserializer),
                _ => deserializer.deserialize_any(self)
            ),
        };
        if result.is_err() {
            self.failed
                .borrow_mut()
                .get_or_insert_with(|| self.place.to_string());
        }
        result
    }
}

impl ValueSeed<'_> {
    //! Read Scalars

    /// Reads the bytes of a value of the native type `T`.
    fn read_native<'de, T, D>(self, deserializer: D) -> Result<Vec<u8>, D::Error>
    where
        T: Element + Serial,
        D: Deserializer<'de>,
    {
        T::deserialize_serial(deserializer)
            .map(Native::new)?
            .to_bytes()
            .map_err(D::Error::custom)
    }

    /// Reads the bytes of an array of the `len` of `u8`.
    fn read_byte_array<'de, D>(self, deserializer: D, len: usize) -> Result<Vec<u8>, D::Error>
    where
        D: Deserializer<'de>,
    {
        let bytes: Vec<u8> = u8::deserialize_values(deserializer, Some(len))?;
        self.check_len::<D::Error>(bytes.len(), len)?;
        Ok(bytes)
    }

    /// Checks that an array of the `len` has the `actual` length.
    fn check_len<E>(self, actual: usize, len: usize) -> Result<(), E>
    where
        E: serde::de::Error,
    {
        if actual == len {
            Ok(())
        } else {
            Err(E::invalid_length(actual, &self))
        }
    }

    /// Gets the bytes of the `decimal` of the `fixed` type.
    fn fixed_bytes<E>(
        self,
        fixed: FixedType,
        decimal: Option<Fixed>,
        unexpected: Unexpected<'_>,
    ) -> Result<Vec<u8>, E>
    where
        E: serde::de::Error,
    {
        decimal
            .map(|decimal: Fixed| decimal.to_bytes(fixed))
            .ok_or_else(|| E::invalid_value(unexpected, &self))
    }

    /// Gets the bytes of a case of an enum with the `tag_number`.
    fn enum_bytes<E>(self, tag_number: u64) -> Result<Vec<u8>, E>
    where
        E: serde::de::Error,
    {
        match u16::try_from(tag_number) {
            Ok(tag_number) if tag_number != 0 => Ok(tag_number.to_le_bytes().to_vec()),
            _ => Err(E::invalid_value(Unexpected::Unsigned(tag_number), &self)),
        }
    }
}

impl<'de> Visitor<'de> for ValueSeed<'_> {
    type Value = Vec<u8>;

    fn expecting(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        match self.type_tag {
            TypeTag::Named(name) => write!(f, "a `{name}`"),
            TypeTag::Fixed(fixed) => write!(f, "the text of a `{fixed}`"),
            TypeTag::Array { len, .. } => write!(f, "an array of length {len}"),
            TypeTag::Set { .. } => f.write_str("a set"),
            TypeTag::Map { .. } => f.write_str("a map"),
            _ => f.write_str("a list"),
        }
    }

    fn visit_str<E>(self, text: &str) -> Result<Self::Value, E>
    where
        E: serde::de::Error,
    {
        let unexpected: Unexpected<'_> = Unexpected::Str(text);
        match self.type_tag {
            TypeTag::Fixed(fixed) => {
                self.fixed_bytes(*fixed, Fixed::from_text(*fixed, text), unexpected)
            }
            TypeTag::Named(name) => match self.codec.type_dec(name).map_err(E::custom)? {
                TypeDec::Enum(enumeration) => {
                    let tag_number: NonZeroU16 = enumeration
                        .case_with_name(text)
                        .map(|case| case.tag_number())
                        .or_else(|| parse_tag(text))
                        .ok_or_else(|| self.unknown_case(text))?;
                    self.enum_bytes(u64::from(tag_number.get()))
                }
                TypeDec::Variant(variant) => self.below()?.read_empty_case(variant, text),
                _ => Err(E::invalid_type(unexpected, &self)),
            },
            _ => Err(E::invalid_type(unexpected, &self)),
        }
    }

    fn visit_u64<E>(self, value: u64) -> Result<Self::Value, E>
    where
        E: serde::de::Error,
    {
        let unexpected: Unexpected<'_> = Unexpected::Unsigned(value);
        if let TypeTag::Fixed(fixed) = self.type_tag {
            let decimal: Option<Fixed> = Fixed::from_integer(*fixed, i128::from(value));
            self.fixed_bytes(*fixed, decimal, unexpected)
        } else if self.codec.layout().is_enum(self.type_tag) {
            self.enum_bytes(value)
        } else {
            Err(E::invalid_type(unexpected, &self))
        }
    }

    fn visit_i64<E>(self, value: i64) -> Result<Self::Value, E>
    where
        E: serde::de::Error,
    {
        let unexpected: Unexpected<'_> = Unexpected::Signed(value);
        if let TypeTag::Fixed(fixed) = self.type_tag {
            let decimal: Option<Fixed> = Fixed::from_integer(*fixed, i128::from(value));
            self.fixed_bytes(*fixed, decimal, unexpected)
        } else {
            Err(E::invalid_type(unexpected, &self))
        }
    }

    fn visit_seq<A>(self, seq: A) -> Result<Self::Value, A::Error>
    where
        A: SeqAccess<'de>,
    {
        let codec: &Codec<'_> = self.codec;
        match self.type_tag {
            TypeTag::List { base } => codec
                .join_list(base, &self.read_elements(base, seq)?)
                .map_err(A::Error::custom),
            TypeTag::Array { len, base } => {
                let elements: Vec<Vec<u8>> = self.read_elements(base, seq)?;
                self.check_len::<A::Error>(elements.len(), len.get() as usize)?;
                codec.join_array(base, &elements).map_err(A::Error::custom)
            }
            TypeTag::Set { base } => {
                let elements: Vec<Vec<u8>> = self.read_elements(base, seq)?;
                let indexes: Vec<usize> = codec
                    .sorted_indexes(base, &elements)
                    .map_err(A::Error::custom)?
                    .ok_or_else(|| A::Error::custom("a repeated element"))?;
                codec
                    .join_list(base, &self.in_order(&indexes, elements))
                    .map_err(A::Error::custom)
            }
            TypeTag::Map { key, value } if !codec.is_text_key(key) => {
                let entries: Vec<Entry> = self.read_pairs(key, value, seq)?;
                self.map_bytes(key, value, entries)
            }
            TypeTag::Named(name) => match codec.type_dec(name).map_err(A::Error::custom)? {
                TypeDec::Struct(structure) => self.below()?.read_field_list(structure, seq),
                _ => Err(A::Error::invalid_type(Unexpected::Seq, &self)),
            },
            _ => Err(A::Error::invalid_type(Unexpected::Seq, &self)),
        }
    }

    fn visit_map<A>(self, map: A) -> Result<Self::Value, A::Error>
    where
        A: MapAccess<'de>,
    {
        let codec: &Codec<'_> = self.codec;
        match self.type_tag {
            TypeTag::Map { key, value } if codec.is_text_key(key) => {
                let entries: Vec<Entry> = self.read_entries(key, value, map)?;
                self.map_bytes(key, value, entries)
            }
            TypeTag::Named(name) => match codec.type_dec(name).map_err(A::Error::custom)? {
                TypeDec::Struct(structure) => self.below()?.read_struct(structure, map),
                TypeDec::Message(message) => self.below()?.read_message(message, map),
                TypeDec::Variant(variant) => self.below()?.read_variant(variant, map),
                _ => Err(A::Error::invalid_type(Unexpected::Map, &self)),
            },
            _ => Err(A::Error::invalid_type(Unexpected::Map, &self)),
        }
    }
}
