use proto_packet_tree::{FloatType, GeneralType, IntegerType, TypeTag};

/// A list type that stores its elements without boxing.
#[derive(Copy, Clone, Debug)]
pub(crate) struct PrimitiveList {
    /// The name of the runtime list type.
    pub(crate) class: &'static str,

    /// The name of the codec of a list in `Lists`.
    pub(crate) list_codec: &'static str,

    /// The name of the function in `Lists` that creates the codec of an array.
    pub(crate) array_codec: &'static str,
}

impl PrimitiveList {
    //! Construction

    /// Gets the list type that stores elements of the `base` type without boxing.
    pub(crate) fn of(base: &TypeTag) -> Option<Self> {
        let (class, list_codec, array_codec): (&str, &str, &str) = match base {
            TypeTag::General(GeneralType::Boolean) => ("BooleanList", "BOOL_LIST", "boolList"),
            TypeTag::General(GeneralType::Character) => ("IntList", "CHAR_LIST", "charList"),
            TypeTag::Integer(integer) => match integer {
                IntegerType::UnsignedInt8 => ("ByteList", "U8_LIST", "u8List"),
                IntegerType::SignedInt8 => ("ByteList", "I8_LIST", "i8List"),
                IntegerType::UnsignedInt16 => ("ShortList", "U16_LIST", "u16List"),
                IntegerType::SignedInt16 => ("ShortList", "I16_LIST", "i16List"),
                IntegerType::UnsignedInt32 => ("IntList", "U32_LIST", "u32List"),
                IntegerType::SignedInt32 => ("IntList", "I32_LIST", "i32List"),
                IntegerType::UnsignedInt64 => ("LongList", "U64_LIST", "u64List"),
                IntegerType::SignedInt64 => ("LongList", "I64_LIST", "i64List"),
                IntegerType::UnsignedInt128 | IntegerType::SignedInt128 => return None,
            },
            TypeTag::Float(FloatType::Float32) => ("FloatList", "F32_LIST", "f32List"),
            TypeTag::Float(FloatType::Float64) => ("DoubleList", "F64_LIST", "f64List"),
            _ => return None,
        };
        Some(Self {
            class,
            list_codec,
            array_codec,
        })
    }
}
