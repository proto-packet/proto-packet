use crate::serial::Serial;
use crate::types::{Probability8, Probability16, Probability32};
use serde::de::{Error, Unexpected, Visitor};
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use std::fmt::Formatter;

/// Implements [Serial] for each probability.
///
/// # Note
/// - A probability is a number from 0 to 1 in a text format, and its bits in a binary one.
/// - The number is the nearest `f64`, which is read back as the same probability.
/// - A number is read as the nearest probability, and one that isn't from 0 to 1 is rejected.
macro_rules! impl_serial_probability {
    ($($type:ty => $bits:ty),*) => {
        $(
            impl Serial for $type {
                fn serialize_serial<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
                where
                    S: Serializer,
                {
                    if serializer.is_human_readable() {
                        serializer.serialize_f64(self.to_f64())
                    } else {
                        self.to_bits().serialize(serializer)
                    }
                }

                fn deserialize_serial<'de, D>(deserializer: D) -> Result<Self, D::Error>
                where
                    D: Deserializer<'de>,
                {
                    if deserializer.is_human_readable() {
                        deserializer
                            .deserialize_any(ProbabilityVisitor)
                            .map(<$type>::from_f64)
                    } else {
                        <$bits>::deserialize(deserializer).map(<$type>::from_bits)
                    }
                }
            }
        )*
    };
}

impl_serial_probability!(
    Probability8 => u8,
    Probability16 => u16,
    Probability32 => u32
);

/// The visitor of the number of a probability, from 0 to 1.
#[must_use]
#[derive(Copy, Clone, Debug)]
struct ProbabilityVisitor;

impl<'de> Visitor<'de> for ProbabilityVisitor {
    type Value = f64;

    fn expecting(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        f.write_str("a number from 0 to 1")
    }

    fn visit_f64<E>(self, value: f64) -> Result<Self::Value, E>
    where
        E: Error,
    {
        if (0.0..=1.0).contains(&value) {
            Ok(value)
        } else {
            Err(E::invalid_value(Unexpected::Float(value), &self))
        }
    }

    fn visit_u64<E>(self, value: u64) -> Result<Self::Value, E>
    where
        E: Error,
    {
        if value <= 1 {
            Ok(value as f64)
        } else {
            Err(E::invalid_value(Unexpected::Unsigned(value), &self))
        }
    }

    fn visit_i64<E>(self, value: i64) -> Result<Self::Value, E>
    where
        E: Error,
    {
        if (0..=1).contains(&value) {
            Ok(value as f64)
        } else {
            Err(E::invalid_value(Unexpected::Signed(value), &self))
        }
    }
}
