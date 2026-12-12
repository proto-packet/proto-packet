use crate::cpp::{CppGenerator, ProjectContext};
use proto_packet_tree::{FloatType, GeneralType, IntegerType, ProbabilityType, TimeType, TypeTag};

impl CppGenerator {
    //! Codecs

    /// Gets the codec of the `type_tag`, with each codec in it after the `scope`.
    ///
    /// (ex: `proto_packet::codec::List<proto_packet::codec::U32>`)
    ///
    /// # Note
    /// - The scope is empty in the `proto_packet::codec` namespace.
    pub(crate) fn scoped_codec(
        &self,
        cx: &ProjectContext,
        type_tag: &TypeTag,
        scope: &str,
    ) -> String {
        let codec: String = match type_tag {
            TypeTag::General(general) => self.general_codec(*general).to_string(),
            TypeTag::Integer(integer) => self.integer_codec(*integer).to_string(),
            TypeTag::Float(float) => self.float_codec(*float).to_string(),
            TypeTag::Fixed(fixed) => {
                format!("FixedCodec<{}, {}>", fixed.precision(), fixed.scale())
            }
            TypeTag::Probability(probability) => self.probability_codec(*probability).to_string(),
            TypeTag::Time(time) => self.time_codec(*time).to_string(),
            TypeTag::Named(name) => {
                let name: String = self.qualified_name(cx, name.to_ref());
                if cx.layout().is_enum(type_tag) {
                    format!("Enum<{name}>")
                } else {
                    format!("Type<{name}>")
                }
            }
            TypeTag::List { base } => format!("List<{}>", self.scoped_codec(cx, base, scope)),
            TypeTag::Array { len, base } => {
                format!("Array<{}, {len}>", self.scoped_codec(cx, base, scope))
            }
            TypeTag::Set { base } => format!("SetCodec<{}>", self.scoped_codec(cx, base, scope)),
            TypeTag::Map { key, value } => {
                format!(
                    "MapCodec<{}, {}>",
                    self.scoped_codec(cx, key, scope),
                    self.scoped_codec(cx, value, scope)
                )
            }
            TypeTag::Option { base } => format!("Option<{}>", self.scoped_codec(cx, base, scope)),
        };
        format!("{scope}{codec}")
    }

    /// Gets the codec of a field or a case of the `type_tag`, which the schema `is_boxed`.
    ///
    /// # Note
    /// - An optional value is boxed as its base type. (see [Self::member_type])
    pub(crate) fn member_codec(
        &self,
        cx: &ProjectContext,
        type_tag: &TypeTag,
        is_boxed: bool,
    ) -> String {
        self.scoped_member_codec(cx, type_tag, is_boxed, "")
    }

    /// Gets the codec of a field or a case, with each codec in it after the `scope`.
    /// (see [Self::member_codec])
    pub(crate) fn scoped_member_codec(
        &self,
        cx: &ProjectContext,
        type_tag: &TypeTag,
        is_boxed: bool,
        scope: &str,
    ) -> String {
        if !cx.layout().is_held_boxed(is_boxed, type_tag) {
            return self.scoped_codec(cx, type_tag, scope);
        }
        match type_tag {
            TypeTag::Option { base } => format!(
                "{scope}Option<{scope}Boxed<{}>>",
                self.scoped_codec(cx, base, scope)
            ),
            _ => format!("{scope}Boxed<{}>", self.scoped_codec(cx, type_tag, scope)),
        }
    }

    /// Gets the codec of the `general` type.
    fn general_codec(&self, general: GeneralType) -> &'static str {
        match general {
            GeneralType::Boolean => "Bool",
            GeneralType::Uuid => "UuidCodec",
            GeneralType::Character => "Char",
            GeneralType::String => "String",
            GeneralType::Bitset => "BitsetCodec",
            GeneralType::BigInt => "BigIntCodec",
        }
    }

    /// Gets the codec of the `float` type.
    fn float_codec(&self, float: FloatType) -> &'static str {
        match float {
            FloatType::Float16 => "F16",
            FloatType::Float32 => "F32",
            FloatType::Float64 => "F64",
            FloatType::Float128 => "F128",
        }
    }

    /// Gets the codec of the `probability` type.
    fn probability_codec(&self, probability: ProbabilityType) -> &'static str {
        match probability {
            ProbabilityType::Probability8 => "P8",
            ProbabilityType::Probability16 => "P16",
            ProbabilityType::Probability32 => "P32",
        }
    }

    /// Gets the codec of the `integer` type.
    fn integer_codec(&self, integer: IntegerType) -> &'static str {
        match integer {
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
        }
    }

    /// Gets the codec of the `time` type.
    fn time_codec(&self, time: TimeType) -> &'static str {
        match time {
            TimeType::Nanotime => "NanotimeCodec",
            TimeType::Microtime => "MicrotimeCodec",
            TimeType::Millitime => "MillitimeCodec",
            TimeType::Date => "DateCodec",
            TimeType::Duration => "DurationCodec",
            TimeType::TimeOfDay => "TimeOfDayCodec",
        }
    }
}
