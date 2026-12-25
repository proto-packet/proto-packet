use proto_packet::Error;
use proto_packet::io::{Element, decode, encode_to_vec};
use proto_packet::serial::Serial;
use serde::{Deserialize, Deserializer, Serialize, Serializer};

/// Runs the `$body` with the native type `$T` of a scalar `$type_tag`, or the `$other` for any
/// other type.
///
/// # Note
/// - A `fixed` isn't a native type here, since its precision and scale are constants of its type.
macro_rules! with_native {
    ($type_tag:expr, $T:ident => $body:expr, _ => $other:expr) => {{
        use proto_packet::types;
        use proto_packet_tree::{
            FloatType, GeneralType, IntegerType, ProbabilityType, TimeType, TypeTag,
        };
        macro_rules! body {
            ($native:ty) => {{
                type $T = $native;
                $body
            }};
        }
        match $type_tag {
            TypeTag::General(GeneralType::Boolean) => body!(bool),
            TypeTag::General(GeneralType::Uuid) => body!(types::Uuid),
            TypeTag::General(GeneralType::Character) => body!(char),
            TypeTag::General(GeneralType::String) => body!(String),
            TypeTag::General(GeneralType::Bitset) => body!(types::Bitset),
            TypeTag::General(GeneralType::BigInt) => body!(types::BigInt),
            TypeTag::Integer(IntegerType::UnsignedInt8) => body!(u8),
            TypeTag::Integer(IntegerType::UnsignedInt16) => body!(u16),
            TypeTag::Integer(IntegerType::UnsignedInt32) => body!(u32),
            TypeTag::Integer(IntegerType::UnsignedInt64) => body!(u64),
            TypeTag::Integer(IntegerType::UnsignedInt128) => body!(u128),
            TypeTag::Integer(IntegerType::SignedInt8) => body!(i8),
            TypeTag::Integer(IntegerType::SignedInt16) => body!(i16),
            TypeTag::Integer(IntegerType::SignedInt32) => body!(i32),
            TypeTag::Integer(IntegerType::SignedInt64) => body!(i64),
            TypeTag::Integer(IntegerType::SignedInt128) => body!(i128),
            TypeTag::Float(FloatType::Float16) => body!(types::Float16),
            TypeTag::Float(FloatType::Float32) => body!(types::Float32),
            TypeTag::Float(FloatType::Float64) => body!(types::Float64),
            TypeTag::Float(FloatType::Float128) => body!(types::Float128),
            TypeTag::Probability(ProbabilityType::Probability8) => body!(types::Probability8),
            TypeTag::Probability(ProbabilityType::Probability16) => body!(types::Probability16),
            TypeTag::Probability(ProbabilityType::Probability32) => body!(types::Probability32),
            TypeTag::Time(TimeType::Nanotime) => body!(types::Nanotime),
            TypeTag::Time(TimeType::Microtime) => body!(types::Microtime),
            TypeTag::Time(TimeType::Millitime) => body!(types::Millitime),
            TypeTag::Time(TimeType::Date) => body!(types::Date),
            TypeTag::Time(TimeType::Duration) => body!(types::Duration),
            TypeTag::Time(TimeType::TimeOfDay) => body!(types::TimeOfDay),
            _ => $other,
        }
    }};
}

pub(crate) use with_native;

/// A value of a native type, in the JSON of the runtime.
#[must_use]
#[derive(Copy, Clone, Debug)]
pub(crate) struct Native<T> {
    value: T,
}

impl<T> Native<T> {
    //! Construction

    /// Creates the [Native].
    pub(crate) const fn new(value: T) -> Self {
        Self { value }
    }
}

impl<T> Native<T>
where
    T: Element,
{
    //! Bytes

    /// Decodes a value from its `bytes`.
    ///
    /// # Errors
    /// Returns an error if the `bytes` aren't a valid encoding.
    pub(crate) fn from_bytes(bytes: &[u8]) -> Result<Self, Error> {
        decode::<T>(bytes).map(Self::new)
    }

    /// Encodes the value to its bytes.
    ///
    /// # Errors
    /// Returns an error if the value can't be encoded.
    pub(crate) fn to_bytes(&self) -> Result<Vec<u8>, Error> {
        encode_to_vec(&self.value)
    }
}

impl<T> Native<T> {
    //! Conversions

    /// Converts the [Native] to its value.
    pub(crate) fn into_value(self) -> T {
        self.value
    }
}

impl<T> Serialize for Native<T>
where
    T: Serial,
{
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        self.value.serialize_serial(serializer)
    }
}

impl<'de, T> Deserialize<'de> for Native<T>
where
    T: Serial,
{
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        T::deserialize_serial(deserializer).map(Self::new)
    }
}
