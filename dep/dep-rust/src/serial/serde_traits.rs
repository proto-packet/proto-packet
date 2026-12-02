use crate::serial::Serial;
use crate::types::{
    Bitset, Date, Duration, Float32, Float64, Microtime, Millitime, Nanotime, TimeOfDay,
};
use serde::{Deserialize, Deserializer, Serialize, Serializer};

/// Implements serde's traits for each runtime type, in its [Serial] form.
///
/// # Note
/// - So a type of the program can hold a runtime type & derive serde's traits.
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
    Float32, Float64, Nanotime, Microtime, Millitime, Date, Duration, TimeOfDay, Bitset
);
