use crate::serial::{Bytes, Serial, serialize_bytes};
use crate::types::{Float32, Float64, Uuid};
use serde::de::{Error, Unexpected, Visitor};
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use std::fmt::Formatter;

/// Implements [Serial] for each type that serde writes as it is.
macro_rules! impl_plain {
    ($($type:ty),*) => {
        $(
            impl Serial for $type {
                const IS_TEXT_KEY: bool = true;

                fn serialize_serial<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
                where
                    S: Serializer,
                {
                    self.serialize(serializer)
                }

                fn deserialize_serial<'de, D>(deserializer: D) -> Result<Self, D::Error>
                where
                    D: Deserializer<'de>,
                {
                    <$type>::deserialize(deserializer)
                }
            }
        )*
    };
}

impl_plain!(u16, u32, i8, i16, i32, char, String);

impl Serial for u8 {
    const IS_TEXT_KEY: bool = true;

    fn serialize_serial<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        serializer.serialize_u8(*self)
    }

    fn deserialize_serial<'de, D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        u8::deserialize(deserializer)
    }

    fn serialize_values<S>(
        values: &[Self],
        _is_array: bool,
        serializer: S,
    ) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        serialize_bytes(values, serializer)
    }

    fn deserialize_values<'de, D>(
        deserializer: D,
        len: Option<usize>,
    ) -> Result<Vec<Self>, D::Error>
    where
        D: Deserializer<'de>,
    {
        Ok(Bytes::deserialize_exact(deserializer, len)?.into_vec())
    }
}

/// A `bool` isn't a text key, so a map of `bool` keys is a list of entries in a text format.
impl Serial for bool {
    fn serialize_serial<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        serializer.serialize_bool(*self)
    }

    fn deserialize_serial<'de, D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        bool::deserialize(deserializer)
    }
}

/// Implements [Serial] for each integer that a parser could read as a float.
///
/// # Note
/// - The integer is text in a text format and a number in a binary one.
macro_rules! impl_quoted {
    ($($type:ty),*) => {
        $(
            impl Serial for $type {
                const IS_TEXT_KEY: bool = true;

                fn serialize_serial<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
                where
                    S: Serializer,
                {
                    if serializer.is_human_readable() {
                        serializer.collect_str(self)
                    } else {
                        self.serialize(serializer)
                    }
                }

                fn deserialize_serial<'de, D>(deserializer: D) -> Result<Self, D::Error>
                where
                    D: Deserializer<'de>,
                {
                    if deserializer.is_human_readable() {
                        deserializer.deserialize_any(QuotedVisitor::<$type>::default())
                    } else {
                        <$type>::deserialize(deserializer)
                    }
                }
            }

            impl<'de> Visitor<'de> for QuotedVisitor<$type> {
                type Value = $type;

                fn expecting(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
                    write!(f, "a `{}` as text or as a number", stringify!($type))
                }

                fn visit_str<E>(self, text: &str) -> Result<Self::Value, E>
                where
                    E: Error,
                {
                    if text.starts_with('+') {
                        return Err(E::invalid_value(Unexpected::Str(text), &self));
                    }
                    text.parse::<$type>()
                        .map_err(|_| E::invalid_value(Unexpected::Str(text), &self))
                }

                fn visit_u64<E>(self, value: u64) -> Result<Self::Value, E>
                where
                    E: Error,
                {
                    <$type>::try_from(value)
                        .map_err(|_| E::invalid_value(Unexpected::Unsigned(value), &self))
                }

                fn visit_i64<E>(self, value: i64) -> Result<Self::Value, E>
                where
                    E: Error,
                {
                    <$type>::try_from(value)
                        .map_err(|_| E::invalid_value(Unexpected::Signed(value), &self))
                }

                fn visit_u128<E>(self, value: u128) -> Result<Self::Value, E>
                where
                    E: Error,
                {
                    <$type>::try_from(value).map_err(|_| E::custom("an integer out of range"))
                }

                fn visit_i128<E>(self, value: i128) -> Result<Self::Value, E>
                where
                    E: Error,
                {
                    <$type>::try_from(value).map_err(|_| E::custom("an integer out of range"))
                }
            }
        )*
    };
}

/// The visitor of an integer that is text or a number.
#[must_use]
#[derive(Copy, Clone, Debug)]
struct QuotedVisitor<T> {
    marker: std::marker::PhantomData<T>,
}

impl<T> Default for QuotedVisitor<T> {
    fn default() -> Self {
        Self {
            marker: std::marker::PhantomData,
        }
    }
}

impl_quoted!(u64, i64, u128, i128);

/// Implements [Serial] for each float, which is a number.
///
/// # Note
/// - In a text format, a float that isn't finite is the text of its name. (ex: `NaN`)
macro_rules! impl_serial_float {
    ($($type:ty => $float:ty),*) => {
        $(
            impl Serial for $type {
                fn serialize_serial<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
                where
                    S: Serializer,
                {
                    let value: $float = self.value();
                    if !serializer.is_human_readable() || value.is_finite() {
                        value.serialize(serializer)
                    } else if value.is_nan() {
                        serializer.serialize_str("NaN")
                    } else if value > 0.0 {
                        serializer.serialize_str("Infinity")
                    } else {
                        serializer.serialize_str("-Infinity")
                    }
                }

                fn deserialize_serial<'de, D>(deserializer: D) -> Result<Self, D::Error>
                where
                    D: Deserializer<'de>,
                {
                    if deserializer.is_human_readable() {
                        deserializer.deserialize_any(FloatVisitor::<$type>::default())
                    } else {
                        <$float>::deserialize(deserializer).map(<$type>::new)
                    }
                }
            }

            impl<'de> Visitor<'de> for FloatVisitor<$type> {
                type Value = $type;

                fn expecting(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
                    f.write_str("a number, `NaN`, `Infinity` or `-Infinity`")
                }

                fn visit_str<E>(self, text: &str) -> Result<Self::Value, E>
                where
                    E: Error,
                {
                    match text {
                        "NaN" => Ok(<$type>::new(<$float>::NAN)),
                        "Infinity" => Ok(<$type>::new(<$float>::INFINITY)),
                        "-Infinity" => Ok(<$type>::new(<$float>::NEG_INFINITY)),
                        _ => Err(E::invalid_value(Unexpected::Str(text), &self)),
                    }
                }

                fn visit_f64<E>(self, value: f64) -> Result<Self::Value, E>
                where
                    E: Error,
                {
                    let float: $float = value as $float;
                    if value.is_finite() && !float.is_finite() {
                        return Err(E::invalid_value(Unexpected::Float(value), &self));
                    }
                    Ok(<$type>::new(float))
                }

                fn visit_u64<E>(self, value: u64) -> Result<Self::Value, E>
                where
                    E: Error,
                {
                    Ok(<$type>::new(value as $float))
                }

                fn visit_i64<E>(self, value: i64) -> Result<Self::Value, E>
                where
                    E: Error,
                {
                    Ok(<$type>::new(value as $float))
                }
            }
        )*
    };
}

/// The visitor of a float that is a number or the text of its name.
#[must_use]
#[derive(Copy, Clone, Debug)]
struct FloatVisitor<T> {
    marker: std::marker::PhantomData<T>,
}

impl<T> Default for FloatVisitor<T> {
    fn default() -> Self {
        Self {
            marker: std::marker::PhantomData,
        }
    }
}

impl_serial_float!(Float32 => f32, Float64 => f64);

/// A `uuid` is its string form in a text format and its 16 bytes in a binary one.
impl Serial for Uuid {
    const IS_TEXT_KEY: bool = true;

    fn serialize_serial<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        self.serialize(serializer)
    }

    fn deserialize_serial<'de, D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        Uuid::deserialize(deserializer)
    }
}
