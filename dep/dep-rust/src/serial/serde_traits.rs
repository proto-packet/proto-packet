use crate::serial::Serial;
use crate::types::{
    BigInt, Bitset, Date, Duration, Fixed64, Fixed128, Float16, Float32, Float64, Float128,
    Microtime, Millitime, Nanotime, Probability8, Probability16, Probability32, TimeOfDay,
};
use serde::{Deserialize, Deserializer, Serialize, Serializer};

/// Implements serde's traits for each runtime type, in its [Serial] form.
///
/// # Note
/// - So a type of the program can hold a runtime type and derive serde's traits.
macro_rules! impl_serde {
    ($($type:ty),*) => {
        $(
            impl Serialize for $type {
                fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
                where
                    S: Serializer,
                {
                    self.serialize_serial(serializer)
                }
            }

            impl<'de> Deserialize<'de> for $type {
                fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
                where
                    D: Deserializer<'de>,
                {
                    <$type>::deserialize_serial(deserializer)
                }
            }
        )*
    };
}

impl_serde!(
    Float16,
    Float32,
    Float64,
    Float128,
    Probability8,
    Probability16,
    Probability32,
    Nanotime,
    Microtime,
    Millitime,
    Date,
    Duration,
    TimeOfDay,
    Bitset,
    BigInt
);

/// Implements serde's traits for each fixed-point decimal type, in its [Serial] form.
macro_rules! impl_serde_fixed {
    ($($type:ident),*) => {
        $(
            impl<const P: u32, const S: u32> Serialize for $type<P, S> {
                fn serialize<Z>(&self, serializer: Z) -> Result<Z::Ok, Z::Error>
                where
                    Z: Serializer,
                {
                    self.serialize_serial(serializer)
                }
            }

            impl<'de, const P: u32, const S: u32> Deserialize<'de> for $type<P, S> {
                fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
                where
                    D: Deserializer<'de>,
                {
                    Self::deserialize_serial(deserializer)
                }
            }
        )*
    };
}

impl_serde_fixed!(Fixed64, Fixed128);
