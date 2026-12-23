use crate::jvm::probability_codec;
use proto_packet_tree::{FloatType, GeneralType, IntegerType, TimeType, TypeTag};

/// Gets the codec of the values of the `type_tag` in `Scalars`, if they are scalars. (ex: `U32`)
pub(crate) fn scalar_codec(type_tag: &TypeTag) -> Option<String> {
    let name: &str = match type_tag {
        TypeTag::General(general) => match general {
            GeneralType::Boolean => "BOOL",
            GeneralType::Character => "CHAR",
            GeneralType::Uuid => "UUID_CODEC",
            GeneralType::String => "STRING",
            GeneralType::Bitset => "BITSET",
            GeneralType::BigInt => "BIG_INT",
        },
        TypeTag::Integer(integer) => match integer {
            IntegerType::UnsignedInt8 => "U8",
            IntegerType::UnsignedInt16 => "U16",
            IntegerType::UnsignedInt32 => "U32",
            IntegerType::UnsignedInt64 => "U64",
            IntegerType::UnsignedInt128 => "U128",
            IntegerType::SignedInt8 => "I8",
            IntegerType::SignedInt16 => "I16",
            IntegerType::SignedInt32 => "I32",
            IntegerType::SignedInt64 => "I64",
            IntegerType::SignedInt128 => "I128",
        },
        TypeTag::Float(float) => match float {
            FloatType::Float16 => "F16",
            FloatType::Float32 => "F32",
            FloatType::Float64 => "F64",
            FloatType::Float128 => "F128",
        },
        TypeTag::Time(time) => match time {
            TimeType::Date => "DATE",
            TimeType::Nanotime => "NANOTIME",
            TimeType::Microtime => "MICROTIME",
            TimeType::Millitime => "MILLITIME",
            TimeType::Duration => "DURATION",
            TimeType::TimeOfDay => "TIME_OF_DAY",
        },
        TypeTag::Probability(probability) => probability_codec(*probability),
        TypeTag::Fixed(fixed) => {
            return Some(format!("fixed({}, {})", fixed.precision(), fixed.scale()));
        }
        _ => return None,
    };
    Some(name.to_string())
}
