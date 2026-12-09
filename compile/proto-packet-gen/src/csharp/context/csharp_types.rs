use crate::csharp::CSharpContext;
use crate::is_byte;
use proto_packet_tree::{FloatType, GeneralType, IntegerType, TimeType, TypeTag};

impl CSharpContext {
    //! Constants

    /// The namespace of the codecs of the runtime.
    pub(crate) const CODECS: &str = "global::ProtoPacket.Codecs";
}

impl CSharpContext {
    //! C# Types

    /// Gets the C# type of the values of the `type_tag`.
    ///
    /// # Note
    /// - A list or an array of `u8` is a byte array.
    /// - An option is a nullable type, or an `Option` of an option.
    pub(crate) fn type_of(&self, type_tag: &TypeTag) -> String {
        match type_tag {
            TypeTag::General(general) => self.general_type(*general).to_string(),
            TypeTag::Integer(integer) => self.integer_type(*integer).to_string(),
            TypeTag::Float(FloatType::Float32) => "float".to_string(),
            TypeTag::Float(FloatType::Float64) => "double".to_string(),
            TypeTag::Time(time) => format!("global::ProtoPacket.{}", self.time_name(*time)),
            TypeTag::Named(name) => self.type_path(name.to_ref()),
            TypeTag::List { base } | TypeTag::Array { base, .. } if is_byte(base) => {
                "byte[]".to_string()
            }
            TypeTag::List { base } => {
                format!(
                    "global::System.Collections.Generic.List<{}>",
                    self.type_of(base)
                )
            }
            TypeTag::Array { base, .. } => format!("{}[]", self.type_of(base)),
            TypeTag::Set { base } => format!(
                "global::System.Collections.Generic.SortedSet<{}>",
                self.key_type_of(base)
            ),
            TypeTag::Map { key, value } => format!(
                "global::System.Collections.Generic.SortedDictionary<{}, {}>",
                self.key_type_of(key),
                self.type_of(value)
            ),
            TypeTag::Option { base } => self.option_type_of(base),
        }
    }

    /// Gets the C# type of the optional values of the `base` type.
    pub(crate) fn option_type_of(&self, base: &TypeTag) -> String {
        if matches!(base, TypeTag::Option { .. }) {
            format!("global::ProtoPacket.Option<{}>", self.type_of(base))
        } else {
            format!("{}?", self.type_of(base))
        }
    }

    /// Gets the C# type of the keys of a map or the elements of a set of the `type_tag`.
    ///
    /// # Note
    /// - A key is never `null`, so an optional key is an `Option`.
    pub(crate) fn key_type_of(&self, type_tag: &TypeTag) -> String {
        match type_tag {
            TypeTag::Option { base } => {
                format!("global::ProtoPacket.Option<{}>", self.type_of(base))
            }
            _ => self.type_of(type_tag),
        }
    }

    /// Checks if the C# type of the values of the `type_tag` is a class.
    pub(crate) fn is_class(&self, type_tag: &TypeTag) -> bool {
        match type_tag {
            TypeTag::General(general) => {
                matches!(general, GeneralType::String | GeneralType::Bitset)
            }
            TypeTag::Integer(_) | TypeTag::Float(_) | TypeTag::Time(_) => false,
            TypeTag::Named(_) => !self.layout().is_enum(type_tag),
            TypeTag::List { .. } | TypeTag::Array { .. } => true,
            TypeTag::Set { .. } | TypeTag::Map { .. } => true,
            TypeTag::Option { base } => {
                !matches!(**base, TypeTag::Option { .. }) && self.is_class(base)
            }
        }
    }

    /// Gets the C# type of the `general` type.
    fn general_type(&self, general: GeneralType) -> &'static str {
        match general {
            GeneralType::Boolean => "bool",
            GeneralType::Uuid => "global::System.Guid",
            GeneralType::Character => "global::System.Text.Rune",
            GeneralType::String => "string",
            GeneralType::Bitset => "global::ProtoPacket.Bitset",
        }
    }

    /// Gets the C# type of the `integer` type.
    fn integer_type(&self, integer: IntegerType) -> &'static str {
        match integer {
            IntegerType::UnsignedInt8 => "byte",
            IntegerType::UnsignedInt16 => "ushort",
            IntegerType::UnsignedInt32 => "uint",
            IntegerType::UnsignedInt64 => "ulong",
            IntegerType::UnsignedInt128 => "global::System.UInt128",
            IntegerType::SignedInt8 => "sbyte",
            IntegerType::SignedInt16 => "short",
            IntegerType::SignedInt32 => "int",
            IntegerType::SignedInt64 => "long",
            IntegerType::SignedInt128 => "global::System.Int128",
        }
    }

    /// Gets the name of the runtime type of the `time` type.
    fn time_name(&self, time: TimeType) -> &'static str {
        match time {
            TimeType::Nanotime => "Nanotime",
            TimeType::Microtime => "Microtime",
            TimeType::Millitime => "Millitime",
            TimeType::Date => "Date",
            TimeType::Duration => "Duration",
            TimeType::TimeOfDay => "TimeOfDay",
        }
    }
}

impl CSharpContext {
    //! C# Codecs

    /// Gets the C# codec of the values of the `type_tag`.
    pub(crate) fn codec_of(&self, type_tag: &TypeTag) -> String {
        let codecs: &str = Self::CODECS;
        match type_tag {
            TypeTag::General(general) => format!("{codecs}.{}", self.general_codec(*general)),
            TypeTag::Integer(integer) => format!("{codecs}.{}", self.integer_codec(*integer)),
            TypeTag::Float(FloatType::Float32) => format!("{codecs}.F32Codec"),
            TypeTag::Float(FloatType::Float64) => format!("{codecs}.F64Codec"),
            TypeTag::Time(time) => format!("{codecs}.{}Codec", self.time_name(*time)),
            TypeTag::Named(name) => self.codec_path(name.to_ref()),
            TypeTag::List { base } if is_byte(base) => format!("{codecs}.BytesCodec"),
            TypeTag::List { base } => self.element_codec("ListCodec", base, None),
            TypeTag::Array { len, base } if is_byte(base) => {
                format!("{codecs}.ByteArrayCodec<{}>", self.length_of(len.get()))
            }
            TypeTag::Array { len, base } => self.element_codec("ArrayCodec", base, Some(len.get())),
            TypeTag::Set { base } => format!(
                "{codecs}.SetCodec<{}, {}>",
                self.key_type_of(base),
                self.key_codec_of(base)
            ),
            TypeTag::Map { key, value } => format!(
                "{codecs}.MapCodec<{}, {}, {}, {}>",
                self.key_type_of(key),
                self.type_of(value),
                self.key_codec_of(key),
                self.codec_of(value)
            ),
            TypeTag::Option { base } => self.option_codec_of(base),
        }
    }

    /// Gets the C# codec of the optional values of the `base` type.
    pub(crate) fn option_codec_of(&self, base: &TypeTag) -> String {
        let codec: &str = if matches!(base, TypeTag::Option { .. }) {
            "OptionCodec"
        } else if self.is_class(base) {
            "NullableCodec"
        } else {
            "ValueNullableCodec"
        };
        self.element_codec(codec, base, None)
    }

    /// Gets the C# codec of the keys of a map or the elements of a set of the `type_tag`.
    pub(crate) fn key_codec_of(&self, type_tag: &TypeTag) -> String {
        match type_tag {
            TypeTag::Option { base } if matches!(**base, TypeTag::Option { .. }) => {
                self.element_codec("OptionCodec", base, None)
            }
            TypeTag::Option { base } => self.element_codec("OptionalKeyCodec", base, None),
            _ => self.codec_of(type_tag),
        }
    }

    /// Gets the runtime `codec` of the values of the `base` type, with the array length `len`.
    fn element_codec(&self, codec: &str, base: &TypeTag, len: Option<u32>) -> String {
        let mut result: String = format!(
            "{}.{codec}<{}, {}",
            Self::CODECS,
            self.type_of(base),
            self.codec_of(base)
        );
        if let Some(len) = len {
            result.push_str(", ");
            result.push_str(self.length_of(len).as_str());
        }
        result.push('>');
        result
    }

    /// Gets the C# type of the array length `len`, from its decimal digits.
    pub(crate) fn length_of(&self, len: u32) -> String {
        if len < 10 {
            format!("{}.Digit{len}", Self::CODECS)
        } else {
            format!(
                "{}.Digits<{}, {}.Digit{}>",
                Self::CODECS,
                self.length_of(len / 10),
                Self::CODECS,
                len % 10
            )
        }
    }

    /// Gets the name of the runtime codec of the `general` type.
    fn general_codec(&self, general: GeneralType) -> &'static str {
        match general {
            GeneralType::Boolean => "BoolCodec",
            GeneralType::Uuid => "UuidCodec",
            GeneralType::Character => "CharCodec",
            GeneralType::String => "StringCodec",
            GeneralType::Bitset => "BitsetCodec",
        }
    }

    /// Gets the name of the runtime codec of the `integer` type.
    fn integer_codec(&self, integer: IntegerType) -> &'static str {
        match integer {
            IntegerType::UnsignedInt8 => "U8Codec",
            IntegerType::UnsignedInt16 => "U16Codec",
            IntegerType::UnsignedInt32 => "U32Codec",
            IntegerType::UnsignedInt64 => "U64Codec",
            IntegerType::UnsignedInt128 => "U128Codec",
            IntegerType::SignedInt8 => "I8Codec",
            IntegerType::SignedInt16 => "I16Codec",
            IntegerType::SignedInt32 => "I32Codec",
            IntegerType::SignedInt64 => "I64Codec",
            IntegerType::SignedInt128 => "I128Codec",
        }
    }
}
