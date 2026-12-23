use crate::kotlin::KotlinFile;
use proto_packet_tree::{FloatType, GeneralType, IntegerType, TypeTag};

/// A scalar type that is stored as a Kotlin primitive.
///
/// # Note
/// - An unsigned integer is the signed type of its size, with the same bits.
/// - A `char` is its code point, as an `Int`.
#[derive(Copy, Clone, Eq, PartialEq, Debug)]
pub(crate) enum Primitive {
    Bool,
    U8,
    U16,
    U32,
    U64,
    I8,
    I16,
    I32,
    I64,
    F32,
    F64,
    Char,
}

impl Primitive {
    //! Construction

    /// Gets the primitive of the `type_tag`, if it is stored as one.
    pub(crate) fn of(type_tag: &TypeTag) -> Option<Self> {
        Some(match type_tag {
            TypeTag::General(GeneralType::Boolean) => Self::Bool,
            TypeTag::General(GeneralType::Character) => Self::Char,
            TypeTag::Integer(integer) => match integer {
                IntegerType::UnsignedInt8 => Self::U8,
                IntegerType::UnsignedInt16 => Self::U16,
                IntegerType::UnsignedInt32 => Self::U32,
                IntegerType::UnsignedInt64 => Self::U64,
                IntegerType::SignedInt8 => Self::I8,
                IntegerType::SignedInt16 => Self::I16,
                IntegerType::SignedInt32 => Self::I32,
                IntegerType::SignedInt64 => Self::I64,
                IntegerType::UnsignedInt128 | IntegerType::SignedInt128 => return None,
            },
            TypeTag::Float(FloatType::Float32) => Self::F32,
            TypeTag::Float(FloatType::Float64) => Self::F64,
            _ => return None,
        })
    }
}

impl Primitive {
    //! Types

    /// Gets the name of the Kotlin type in the `kotlin` package.
    pub(crate) const fn type_name(self) -> &'static str {
        match self {
            Self::Bool => "Boolean",
            Self::U8 | Self::I8 => "Byte",
            Self::U16 | Self::I16 => "Short",
            Self::U32 | Self::I32 | Self::Char => "Int",
            Self::U64 | Self::I64 => "Long",
            Self::F32 => "Float",
            Self::F64 => "Double",
        }
    }

    /// Gets the Kotlin type.
    pub(crate) fn kotlin_type(self, file: &KotlinFile) -> String {
        file.kt(self.type_name())
    }

    /// Checks if it is a float, which is normalized and compared as a number.
    pub(crate) const fn is_float(self) -> bool {
        matches!(self, Self::F32 | Self::F64)
    }

    /// Gets the size of a value.
    pub(crate) const fn size(self) -> usize {
        match self {
            Self::Bool | Self::U8 | Self::I8 => 1,
            Self::U16 | Self::I16 => 2,
            Self::U32 | Self::I32 | Self::F32 | Self::Char => 4,
            Self::U64 | Self::I64 | Self::F64 => 8,
        }
    }

    /// Gets the name of the codec of the boxed values in `Scalars`.
    pub(crate) const fn codec_name(self) -> &'static str {
        match self {
            Self::Bool => "BOOL",
            Self::U8 => "U8",
            Self::U16 => "U16",
            Self::U32 => "U32",
            Self::U64 => "U64",
            Self::I8 => "I8",
            Self::I16 => "I16",
            Self::I32 => "I32",
            Self::I64 => "I64",
            Self::F32 => "F32",
            Self::F64 => "F64",
            Self::Char => "CHAR",
        }
    }
}

impl Primitive {
    //! Encoding

    /// Gets the statement that writes the `value` to the `writer`.
    pub(crate) fn write(self, writer: &str, value: &str) -> String {
        match self {
            Self::Bool => format!("{writer}.writeByte(if ({value}) 1 else 0)"),
            Self::U8 | Self::I8 => format!("{writer}.writeByte({value}.toInt())"),
            Self::U16 | Self::I16 => format!("{writer}.writeShort({value}.toInt())"),
            Self::U32 | Self::I32 => format!("{writer}.writeInt({value})"),
            Self::U64 | Self::I64 => format!("{writer}.writeLong({value})"),
            Self::F32 => format!("{writer}.writeFloat({value})"),
            Self::F64 => format!("{writer}.writeDouble({value})"),
            Self::Char => format!("{writer}.writeChar({value})"),
        }
    }

    /// Gets the expression that reads a value at the `offset` of the `bytes`.
    pub(crate) fn read(self, file: &KotlinFile, bytes: &str, offset: &str) -> String {
        let read: &str = match self {
            Self::Bool => "bool",
            Self::U8 | Self::I8 => "u8",
            Self::U16 | Self::I16 => "u16",
            Self::U32 | Self::I32 => "u32",
            Self::U64 | Self::I64 => "u64",
            Self::F32 => "f32",
            Self::F64 => "f64",
            Self::Char => "character",
        };
        format!("{}.{read}({bytes}, {offset})", file.rt("codec.Read"))
    }
}

impl Primitive {
    //! Order

    /// Gets the expression that compares the values `a` and `b`.
    pub(crate) fn compare(self, file: &KotlinFile, a: &str, b: &str) -> String {
        match self {
            Self::U8 => format!("{a}.toUByte().compareTo({b}.toUByte())"),
            Self::U16 => format!("{a}.toUShort().compareTo({b}.toUShort())"),
            Self::U32 => format!("{a}.toUInt().compareTo({b}.toUInt())"),
            Self::U64 => format!("{a}.toULong().compareTo({b}.toULong())"),
            Self::F32 | Self::F64 => format!("{}.compare({a}, {b})", file.rt("codec.Floats")),
            _ => format!("{a}.compareTo({b})"),
        }
    }

    /// Gets the expression that checks if the values `a` and `b` are equal.
    ///
    /// # Note
    /// - Floats are equal by their order, so the NaN is equal to itself.
    pub(crate) fn equal(self, file: &KotlinFile, a: &str, b: &str) -> String {
        if self.is_float() {
            format!("{} == 0", self.compare(file, a, b))
        } else {
            format!("{a} == {b}")
        }
    }

    /// Gets the expression of the text of the `value`, for a `toString`.
    pub(crate) fn text(self, file: &KotlinFile, value: &str) -> String {
        match self {
            Self::U8 => format!("{value}.toUByte()"),
            Self::U16 => format!("{value}.toUShort()"),
            Self::U32 => format!("{value}.toUInt()"),
            Self::U64 => format!("{value}.toULong()"),
            Self::Char => format!("{}.toString({value})", file.name("java.lang.Character")),
            _ => value.to_string(),
        }
    }
}

impl Primitive {
    //! JSON

    /// Gets the statement that writes the JSON of the `value` to the `writer`.
    ///
    /// # Note
    /// - A 64-bit integer is text, so no JSON reader loses its precision.
    pub(crate) fn write_json(self, file: &KotlinFile, writer: &str, value: &str) -> String {
        let json: String = match self {
            Self::U8 => format!("{value}.toUByte().toLong()"),
            Self::U16 => format!("{value}.toUShort().toLong()"),
            Self::U32 => format!("{value}.toUInt().toLong()"),
            Self::U64 => format!("{value}.toULong().toString()"),
            Self::I8 | Self::I16 | Self::I32 => format!("{value}.toLong()"),
            Self::I64 => format!("{value}.toString()"),
            Self::Char => format!("{}.toString({value})", file.name("java.lang.Character")),
            Self::Bool | Self::F32 | Self::F64 => value.to_string(),
        };
        format!("{writer}.value({json})")
    }

    /// Gets the expression that reads a value from the JSON of the `reader`.
    pub(crate) fn read_json(self, file: &KotlinFile, reader: &str) -> String {
        let json: String = file.rt("codec.Json");
        match self {
            Self::Bool => format!("{reader}.nextBoolean()"),
            Self::U8 => format!("{json}.readInt({reader}, 0, 0xFF).toByte()"),
            Self::U16 => format!("{json}.readInt({reader}, 0, 0xFFFF).toShort()"),
            Self::U32 => format!("{json}.readInt({reader}, 0, 0xFFFF_FFFFL).toInt()"),
            Self::U64 => format!("{json}.readU64({reader})"),
            Self::I8 => format!("{json}.readInt({reader}, -0x80, 0x7F).toByte()"),
            Self::I16 => format!("{json}.readInt({reader}, -0x8000, 0x7FFF).toShort()"),
            Self::I32 => format!("{json}.readInt({reader}, -0x8000_0000L, 0x7FFF_FFFF).toInt()"),
            Self::I64 => format!("{json}.readI64({reader})"),
            Self::F32 => format!(
                "{}.normalize({json}.readF32({reader}))",
                file.rt("codec.Floats")
            ),
            Self::F64 => format!(
                "{}.normalize({json}.readF64({reader}))",
                file.rt("codec.Floats")
            ),
            Self::Char => format!("{json}.readChar({reader})"),
        }
    }
}
