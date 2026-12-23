use crate::java::JavaFile;
use proto_packet_tree::{FloatType, GeneralType, IntegerType, TimeType, TypeTag};

/// A scalar type that is stored as a Java primitive.
///
/// # Note
/// - An unsigned integer is the signed type of its size, with the same bits.
/// - A `char` is its code point, as an `int`.
/// - A time is stored as its number, and a getter wraps it in its runtime type.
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
    Date,
    Nanotime,
    Microtime,
    Millitime,
    Duration,
    TimeOfDay,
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
            TypeTag::Time(time) => match time {
                TimeType::Date => Self::Date,
                TimeType::Nanotime => Self::Nanotime,
                TimeType::Microtime => Self::Microtime,
                TimeType::Millitime => Self::Millitime,
                TimeType::Duration => Self::Duration,
                TimeType::TimeOfDay => Self::TimeOfDay,
            },
            _ => return None,
        })
    }
}

impl Primitive {
    //! Types

    /// Gets the Java primitive type it is stored as.
    pub(crate) const fn stored(self) -> &'static str {
        match self {
            Self::Bool => "boolean",
            Self::U8 | Self::I8 => "byte",
            Self::U16 | Self::I16 => "short",
            Self::U32 | Self::I32 | Self::Char | Self::Date => "int",
            Self::U64 | Self::I64 => "long",
            Self::F32 => "float",
            Self::F64 => "double",
            Self::Nanotime | Self::Microtime | Self::Millitime | Self::Duration => "long",
            Self::TimeOfDay => "long",
        }
    }

    /// Gets the name of the runtime type of a time.
    pub(crate) const fn time_type(self) -> Option<&'static str> {
        match self {
            Self::Date => Some("Date"),
            Self::Nanotime => Some("Nanotime"),
            Self::Microtime => Some("Microtime"),
            Self::Millitime => Some("Millitime"),
            Self::Duration => Some("Duration"),
            Self::TimeOfDay => Some("TimeOfDay"),
            _ => None,
        }
    }

    /// Checks if it is a time, which a getter wraps in its runtime type.
    pub(crate) const fn is_time(self) -> bool {
        self.time_type().is_some()
    }

    /// Gets the type of a value, which is the runtime type of a time, or the stored type.
    pub(crate) fn value_type(self, file: &JavaFile) -> String {
        match self.time_type() {
            Some(name) => file.rt(format!("types.{name}").as_str()),
            None => self.stored().to_string(),
        }
    }

    /// Gets the boxed type of a value.
    pub(crate) fn boxed(self, file: &JavaFile) -> String {
        match self {
            Self::Bool => "Boolean".to_string(),
            Self::U8 | Self::I8 => "Byte".to_string(),
            Self::U16 | Self::I16 => "Short".to_string(),
            Self::U32 | Self::I32 | Self::Char => "Integer".to_string(),
            Self::U64 | Self::I64 => "Long".to_string(),
            Self::F32 => "Float".to_string(),
            Self::F64 => "Double".to_string(),
            _ => self.value_type(file),
        }
    }

    /// Gets the unit of the stored number of a time, for the name of its getter.
    pub(crate) const fn time_unit(self) -> Option<&'static str> {
        match self {
            Self::Date => Some("Days"),
            Self::Microtime => Some("Micros"),
            Self::Millitime => Some("Millis"),
            Self::Nanotime | Self::Duration | Self::TimeOfDay => Some("Nanos"),
            _ => None,
        }
    }

    /// Gets the accessor of the stored number of a value of the runtime type of a time.
    pub(crate) const fn time_accessor(self) -> &'static str {
        match self {
            Self::Date => "days",
            Self::Microtime => "micros",
            Self::Millitime => "millis",
            _ => "nanos",
        }
    }

    /// Gets the zero of the stored type.
    pub(crate) const fn zero(self) -> &'static str {
        match self {
            Self::Bool => "false",
            Self::F32 => "0.0f",
            Self::F64 => "0.0",
            Self::U8 | Self::I8 => "(byte) 0",
            Self::U16 | Self::I16 => "(short) 0",
            Self::U64 | Self::I64 => "0L",
            Self::Nanotime | Self::Microtime | Self::Millitime | Self::Duration => "0L",
            Self::TimeOfDay => "0L",
            _ => "0",
        }
    }

    /// Gets the size of a value.
    pub(crate) const fn size(self) -> usize {
        match self {
            Self::Bool | Self::U8 | Self::I8 => 1,
            Self::U16 | Self::I16 => 2,
            Self::U32 | Self::I32 | Self::F32 | Self::Char | Self::Date => 4,
            _ => 8,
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
            Self::Date => "DATE",
            Self::Nanotime => "NANOTIME",
            Self::Microtime => "MICROTIME",
            Self::Millitime => "MILLITIME",
            Self::Duration => "DURATION",
            Self::TimeOfDay => "TIME_OF_DAY",
        }
    }

    /// Gets the codec of the boxed values.
    pub(crate) fn codec(self, file: &JavaFile) -> String {
        format!("{}.{}", file.rt("codec.Scalars"), self.codec_name())
    }
}

impl Primitive {
    //! Values

    /// Gets the stored number of the `value` of the value type.
    ///
    /// # Note
    /// - A float is normalized, so `-0.0` is `0.0` and each `NaN` is the same.
    pub(crate) fn to_stored(self, file: &JavaFile, value: &str) -> String {
        match self {
            Self::F32 | Self::F64 => format!("{}.normalize({value})", file.rt("codec.Floats")),
            _ if self.is_time() => format!("{value}.{}()", self.time_accessor()),
            _ => value.to_string(),
        }
    }

    /// Gets the value of the value type of the `stored` number.
    pub(crate) fn to_value(self, file: &JavaFile, stored: &str) -> String {
        match self.time_type() {
            Some(name) => format!(
                "new {}({stored})",
                file.rt(format!("types.{name}").as_str())
            ),
            None => stored.to_string(),
        }
    }
}

impl Primitive {
    //! Encoding

    /// Gets the statement that writes the `stored` number to the `writer`.
    pub(crate) fn write(self, writer: &str, stored: &str) -> String {
        match self {
            Self::Bool => format!("{writer}.writeByte({stored} ? 1 : 0)"),
            Self::U8 | Self::I8 => format!("{writer}.writeByte({stored})"),
            Self::U16 | Self::I16 => format!("{writer}.writeShort({stored})"),
            Self::U32 | Self::I32 | Self::Date => format!("{writer}.writeInt({stored})"),
            Self::F32 => format!("{writer}.writeFloat({stored})"),
            Self::F64 => format!("{writer}.writeDouble({stored})"),
            Self::Char => format!("{writer}.writeChar({stored})"),
            _ => format!("{writer}.writeLong({stored})"),
        }
    }

    /// Gets the expression that reads the stored number at the `offset` of the `bytes`.
    pub(crate) fn read(self, file: &JavaFile, bytes: &str, offset: &str) -> String {
        let read: &str = match self {
            Self::Bool => "bool",
            Self::U8 | Self::I8 => "u8",
            Self::U16 | Self::I16 => "u16",
            Self::U32 | Self::I32 | Self::Date => "u32",
            Self::F32 => "f32",
            Self::F64 => "f64",
            Self::Char => "character",
            Self::TimeOfDay => "timeOfDay",
            _ => "u64",
        };
        format!("{}.{read}({bytes}, {offset})", file.rt("codec.Read"))
    }
}

impl Primitive {
    //! Order

    /// Gets the expression that compares the stored numbers `a` and `b`.
    pub(crate) fn compare(self, a: &str, b: &str) -> String {
        let function: &str = match self {
            Self::Bool => "Boolean.compare",
            Self::U8 => "Byte.compareUnsigned",
            Self::U16 => "Short.compareUnsigned",
            Self::U32 => "Integer.compareUnsigned",
            Self::U64 => "Long.compareUnsigned",
            Self::I8 => "Byte.compare",
            Self::I16 => "Short.compare",
            Self::I32 | Self::Char | Self::Date => "Integer.compare",
            Self::F32 => "Float.compare",
            Self::F64 => "Double.compare",
            _ => "Long.compare",
        };
        format!("{function}({a}, {b})")
    }

    /// Gets the expression of the bits the `stored` number is written as.
    ///
    /// # Note
    /// - A float is stored normalized, so its bits are the bits it is written as.
    pub(crate) fn bits(self, stored: &str) -> String {
        match self {
            Self::Bool => format!("({stored} ? 1 : 0)"),
            Self::F32 => format!("Float.floatToIntBits({stored})"),
            Self::F64 => format!("Double.doubleToLongBits({stored})"),
            _ => stored.to_string(),
        }
    }

    /// Gets the expression that checks if the stored numbers `a` and `b` are equal.
    pub(crate) fn equal(self, a: &str, b: &str) -> String {
        match self {
            Self::F32 | Self::F64 => format!("{} == 0", self.compare(a, b)),
            _ => format!("{a} == {b}"),
        }
    }

    /// Gets the expression of the hash code of the stored number.
    pub(crate) fn hash(self, stored: &str) -> String {
        let boxed: &str = match self.stored() {
            "boolean" => "Boolean",
            "byte" => "Byte",
            "short" => "Short",
            "int" => "Integer",
            "float" => "Float",
            "double" => "Double",
            _ => "Long",
        };
        format!("{boxed}.hashCode({stored})")
    }

    /// Gets the expression of the text of the stored number, for a `toString`.
    pub(crate) fn text(self, file: &JavaFile, stored: &str) -> String {
        match self {
            Self::U8 => format!("Byte.toUnsignedInt({stored})"),
            Self::U16 => format!("Short.toUnsignedInt({stored})"),
            Self::U32 => format!("Integer.toUnsignedString({stored})"),
            Self::U64 => format!("Long.toUnsignedString({stored})"),
            Self::Char => format!("Character.toString({stored})"),
            _ if self.is_time() => self.to_value(file, stored),
            _ => stored.to_string(),
        }
    }
}

impl Primitive {
    //! JSON

    /// Gets the statement that writes the stored number as JSON to the `writer`.
    pub(crate) fn write_json(self, file: &JavaFile, writer: &str, stored: &str) -> String {
        let value: String = match self {
            Self::U8 => format!("Byte.toUnsignedInt({stored})"),
            Self::U16 => format!("Short.toUnsignedInt({stored})"),
            Self::U32 => format!("Integer.toUnsignedLong({stored})"),
            Self::U64 => format!("Long.toUnsignedString({stored})"),
            Self::I64 | Self::Nanotime | Self::Microtime | Self::Millitime | Self::Duration => {
                format!("Long.toString({stored})")
            }
            Self::Char => format!("Character.toString({stored})"),
            Self::Date | Self::TimeOfDay => format!("{}.toString()", self.to_value(file, stored)),
            _ => stored.to_string(),
        };
        format!("{writer}.value({value})")
    }

    /// Gets the expression that reads the stored number from the JSON of the `reader`.
    pub(crate) fn read_json(self, file: &JavaFile, reader: &str) -> String {
        let json: String = file.rt("codec.Json");
        match self {
            Self::Bool => format!("{reader}.nextBoolean()"),
            Self::U8 => format!("(byte) {json}.readInt({reader}, 0, 0xFF)"),
            Self::U16 => format!("(short) {json}.readInt({reader}, 0, 0xFFFF)"),
            Self::U32 => format!("(int) {json}.readInt({reader}, 0, 0xFFFF_FFFFL)"),
            Self::U64 => format!("{json}.readU64({reader})"),
            Self::I8 => format!("(byte) {json}.readInt({reader}, Byte.MIN_VALUE, Byte.MAX_VALUE)"),
            Self::I16 => {
                format!("(short) {json}.readInt({reader}, Short.MIN_VALUE, Short.MAX_VALUE)")
            }
            Self::I32 => {
                format!("(int) {json}.readInt({reader}, Integer.MIN_VALUE, Integer.MAX_VALUE)")
            }
            Self::F32 => self.to_stored(file, format!("{json}.readF32({reader})").as_str()),
            Self::F64 => self.to_stored(file, format!("{json}.readF64({reader})").as_str()),
            Self::Char => format!("{json}.readChar({reader})"),
            Self::Date => format!("{json}.readDate({reader})"),
            Self::TimeOfDay => format!("{json}.readTimeOfDay({reader})"),
            _ => format!("{json}.readI64({reader})"),
        }
    }
}
