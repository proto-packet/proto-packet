use crate::serial::Serial;
use crate::types::{Float16, Float128};
use serde::de::{Error, Unexpected, Visitor};
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use std::fmt::Formatter;

/// An `f16` is a number in a text format and its bits in a binary one.
///
/// # Note
/// - The number is the shortest `f64` that is read back as the float. (ex: `0.1`)
/// - A float that isn't finite is the text of its name. (ex: `NaN`)
/// - A number is read as the nearest float, and one past the largest float is rejected.
impl Serial for Float16 {
    fn serialize_serial<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        if !serializer.is_human_readable() {
            self.to_bits().serialize(serializer)
        } else if self.is_finite() {
            serializer.serialize_f64(self.to_shortest_f64())
        } else {
            serializer.serialize_str(float_name(self.is_nan(), self.is_sign_negative()))
        }
    }

    fn deserialize_serial<'de, D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        if deserializer.is_human_readable() {
            deserializer.deserialize_any(Float16Visitor)
        } else {
            u16::deserialize(deserializer).map(Float16::from_bits_normalized)
        }
    }
}

/// Gets the name of a float that isn't finite.
fn float_name(is_nan: bool, is_negative: bool) -> &'static str {
    if is_nan {
        "NaN"
    } else if is_negative {
        "-Infinity"
    } else {
        "Infinity"
    }
}

/// The visitor of an `f16` that is a number or the text of its name.
#[must_use]
#[derive(Copy, Clone, Debug)]
struct Float16Visitor;

impl Float16Visitor {
    //! Values

    /// Gets the float nearest to the `value`, if it isn't past the largest float.
    fn nearest<E>(self, value: f64, unexpected: Unexpected<'_>) -> Result<Float16, E>
    where
        E: Error,
    {
        let float: Float16 = Float16::from_f64(value);
        if value.is_finite() && !float.is_finite() {
            Err(E::invalid_value(unexpected, &self))
        } else {
            Ok(float)
        }
    }
}

impl<'de> Visitor<'de> for Float16Visitor {
    type Value = Float16;

    fn expecting(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        f.write_str("a number, `NaN`, `Infinity` or `-Infinity`")
    }

    fn visit_str<E>(self, text: &str) -> Result<Self::Value, E>
    where
        E: Error,
    {
        match text {
            "NaN" => Ok(Float16::NAN),
            "Infinity" => Ok(Float16::INFINITY),
            "-Infinity" => Ok(Float16::NEG_INFINITY),
            _ => Err(E::invalid_value(Unexpected::Str(text), &self)),
        }
    }

    fn visit_f64<E>(self, value: f64) -> Result<Self::Value, E>
    where
        E: Error,
    {
        self.nearest(value, Unexpected::Float(value))
    }

    fn visit_u64<E>(self, value: u64) -> Result<Self::Value, E>
    where
        E: Error,
    {
        self.nearest(value as f64, Unexpected::Unsigned(value))
    }

    fn visit_i64<E>(self, value: i64) -> Result<Self::Value, E>
    where
        E: Error,
    {
        self.nearest(value as f64, Unexpected::Signed(value))
    }
}

/// An `f128` is text in a text format and its bits in a binary one.
///
/// # Note
/// - The text is the shortest decimal that is read back as the float, so no precision is lost.
/// - A number would be read as an `f64`, so it would lose precision and it isn't read.
/// - A float that isn't finite is the text of its name. (ex: `NaN`)
impl Serial for Float128 {
    fn serialize_serial<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        if serializer.is_human_readable() {
            serializer.serialize_str(self.to_text().as_str())
        } else {
            self.to_bits().serialize(serializer)
        }
    }

    fn deserialize_serial<'de, D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        if deserializer.is_human_readable() {
            deserializer.deserialize_str(Float128Visitor)
        } else {
            u128::deserialize(deserializer).map(Float128::from_bits_normalized)
        }
    }
}

/// The visitor of the text of an `f128`.
#[must_use]
#[derive(Copy, Clone, Debug)]
struct Float128Visitor;

impl<'de> Visitor<'de> for Float128Visitor {
    type Value = Float128;

    fn expecting(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        f.write_str("the text of a number, `NaN`, `Infinity` or `-Infinity`")
    }

    fn visit_str<E>(self, text: &str) -> Result<Self::Value, E>
    where
        E: Error,
    {
        Float128::from_text(text).ok_or_else(|| E::invalid_value(Unexpected::Str(text), &self))
    }
}
