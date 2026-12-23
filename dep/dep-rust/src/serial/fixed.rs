use crate::serial::Serial;
use crate::types::{Fixed64, Fixed128};
use serde::de::{Error, Unexpected, Visitor};
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use std::fmt::Formatter;
use std::marker::PhantomData;

/// Implements [Serial] for each fixed-point decimal type.
///
/// # Note
/// - A decimal is its text in a text format, so no precision is lost. (ex: `"12.50"`)
/// - The text has exactly `S` digits after the point, and no point when `S` is 0.
/// - Text with fewer digits after the point is read too, and so is an integer number.
/// - A decimal is its scaled integer in a binary format.
/// - A decimal can be the key of a map in a text format.
macro_rules! impl_serial_fixed {
    ($($type:ident => $int:ty),*) => {
        $(
            impl<const P: u32, const S: u32> Serial for $type<P, S> {
                const IS_TEXT_KEY: bool = true;

                fn serialize_serial<Z>(&self, serializer: Z) -> Result<Z::Ok, Z::Error>
                where
                    Z: Serializer,
                {
                    if serializer.is_human_readable() {
                        serializer.collect_str(self)
                    } else {
                        self.scaled().serialize(serializer)
                    }
                }

                fn deserialize_serial<'de, D>(deserializer: D) -> Result<Self, D::Error>
                where
                    D: Deserializer<'de>,
                {
                    if deserializer.is_human_readable() {
                        deserializer.deserialize_any(FixedVisitor::<Self>::default())
                    } else {
                        let scaled: $int = <$int>::deserialize(deserializer)?;
                        Self::from_scaled(scaled)
                            .ok_or_else(|| D::Error::custom("a decimal with too many digits"))
                    }
                }
            }

            impl<'de, const P: u32, const S: u32> Visitor<'de> for FixedVisitor<$type<P, S>> {
                type Value = $type<P, S>;

                fn expecting(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
                    write!(f, "the text of a decimal of {P} digits, {S} after the point")
                }

                fn visit_str<E>(self, text: &str) -> Result<Self::Value, E>
                where
                    E: Error,
                {
                    <$type<P, S>>::from_text(text)
                        .ok_or_else(|| E::invalid_value(Unexpected::Str(text), &self))
                }

                fn visit_u64<E>(self, value: u64) -> Result<Self::Value, E>
                where
                    E: Error,
                {
                    let _ = <$type<P, S>>::MAX_SCALED;
                    <$int>::try_from(value)
                        .ok()
                        .and_then(|n: $int| n.checked_mul(<$int>::pow(10, S)))
                        .and_then(<$type<P, S>>::from_scaled)
                        .ok_or_else(|| E::invalid_value(Unexpected::Unsigned(value), &self))
                }

                fn visit_i64<E>(self, value: i64) -> Result<Self::Value, E>
                where
                    E: Error,
                {
                    let _ = <$type<P, S>>::MAX_SCALED;
                    <$int>::from(value)
                        .checked_mul(<$int>::pow(10, S))
                        .and_then(<$type<P, S>>::from_scaled)
                        .ok_or_else(|| E::invalid_value(Unexpected::Signed(value), &self))
                }

                fn visit_u128<E>(self, value: u128) -> Result<Self::Value, E>
                where
                    E: Error,
                {
                    let _ = <$type<P, S>>::MAX_SCALED;
                    <$int>::try_from(value)
                        .ok()
                        .and_then(|n: $int| n.checked_mul(<$int>::pow(10, S)))
                        .and_then(<$type<P, S>>::from_scaled)
                        .ok_or_else(|| E::custom("a decimal out of range"))
                }

                fn visit_i128<E>(self, value: i128) -> Result<Self::Value, E>
                where
                    E: Error,
                {
                    let _ = <$type<P, S>>::MAX_SCALED;
                    <$int>::try_from(value)
                        .ok()
                        .and_then(|n: $int| n.checked_mul(<$int>::pow(10, S)))
                        .and_then(<$type<P, S>>::from_scaled)
                        .ok_or_else(|| E::custom("a decimal out of range"))
                }
            }
        )*
    };
}

/// The visitor of a decimal that is text or an integer number.
#[must_use]
#[derive(Copy, Clone, Debug)]
struct FixedVisitor<T> {
    marker: PhantomData<T>,
}

impl<T> Default for FixedVisitor<T> {
    fn default() -> Self {
        Self {
            marker: PhantomData,
        }
    }
}

impl_serial_fixed!(Fixed64 => i64, Fixed128 => i128);
