use crate::is_byte;
use crate::python::{ModuleContext, PythonGenerator};
use proto_packet_tree::{FloatType, GeneralType, IntegerType, ProbabilityType, TimeType, TypeTag};

/// A value a `struct.Struct` packs and unpacks as a raw value.
#[must_use]
#[derive(Clone, Debug)]
pub(crate) struct Packed {
    /// The format code. (ex: `i` or `16s`)
    pub(crate) code: String,

    /// The fn that converts a raw value to the value, if it isn't the value. (ex: `pps.CHAR.of`)
    pub(crate) of: Option<String>,

    /// The fn that converts a value to its raw value, if it isn't the value.
    pub(crate) raw: Option<String>,

    /// The raw value of an absent value, which packs to zeros.
    pub(crate) zero: &'static str,

    /// The fn that checks the bytes of a float, which unpacks `-0.0` and any NaN.
    pub(crate) float_check: Option<&'static str>,
}

impl Packed {
    //! Construction

    /// Creates a packed value of the `code`, which is its raw value.
    fn new<S>(code: S, zero: &'static str) -> Self
    where
        S: Into<String>,
    {
        Self {
            code: code.into(),
            of: None,
            raw: None,
            zero,
            float_check: None,
        }
    }

    /// Creates a packed value of the `code`, converted to and from its raw value by the `codec`.
    fn converted<S>(code: S, zero: &'static str, codec: &str) -> Self
    where
        S: Into<String>,
    {
        Self {
            code: code.into(),
            of: Some(format!("{codec}.of")),
            raw: Some(format!("{codec}.raw")),
            zero,
            float_check: None,
        }
    }

    /// Creates a packed value of the `code`, converted from its raw value by the `codec`.
    ///
    /// # Note
    /// - A value is its own raw value, since it is an `int`. (ex: `pp.Date`)
    fn decoded<S>(code: S, codec: &str) -> Self
    where
        S: Into<String>,
    {
        Self {
            of: Some(format!("{codec}.of")),
            ..Self::new(code, "0")
        }
    }
}

impl PythonGenerator {
    //! Packed

    /// Gets how a value of the `type_tag` is packed, if it is one that a `struct.Struct` packs.
    ///
    /// # Note
    /// - The `codec` is the code of the codec of the type. (ex: `pps.CHAR`)
    pub(crate) fn packed(
        &self,
        context: &ModuleContext<'_>,
        type_tag: &TypeTag,
        codec: &str,
    ) -> Option<Packed> {
        match type_tag {
            TypeTag::Integer(integer) => Some(self.packed_integer(*integer, codec)),
            TypeTag::Float(FloatType::Float128) => Some(Packed::converted("16s", "b\"\"", codec)),
            TypeTag::Float(float) => Some(self.packed_float(*float)),
            TypeTag::Fixed(fixed) if fixed.is_i64() => Some(Packed::converted("q", "0", codec)),
            TypeTag::Fixed(_) => Some(Packed::converted("16s", "b\"\"", codec)),
            TypeTag::Probability(probability) => Some(self.packed_probability(*probability, codec)),
            TypeTag::General(GeneralType::Character) => Some(Packed::converted("I", "0", codec)),
            TypeTag::General(GeneralType::Uuid) => Some(Packed::converted("16s", "b\"\"", codec)),
            TypeTag::Time(time) => Some(self.packed_time(*time, codec)),
            TypeTag::Named(_) if context.is_enum(type_tag) => {
                Some(Packed::converted("H", "0", codec))
            }
            TypeTag::Array { len, base } if is_byte(base) => Some(Packed {
                of: None,
                ..Packed::converted(format!("{len}s"), "b\"\"", codec)
            }),
            _ => None,
        }
    }

    /// Gets how a value of the `integer` type is packed.
    fn packed_integer(&self, integer: IntegerType, codec: &str) -> Packed {
        let code: &str = match integer {
            IntegerType::UnsignedInt8 => "B",
            IntegerType::UnsignedInt16 => "H",
            IntegerType::UnsignedInt32 => "I",
            IntegerType::UnsignedInt64 => "Q",
            IntegerType::SignedInt8 => "b",
            IntegerType::SignedInt16 => "h",
            IntegerType::SignedInt32 => "i",
            IntegerType::SignedInt64 => "q",
            IntegerType::UnsignedInt128 | IntegerType::SignedInt128 => {
                return Packed::converted("16s", "b\"\"", codec);
            }
        };
        Packed::new(code, "0")
    }

    /// Gets how a value of the `float` type is packed, other than an `f128`.
    fn packed_float(&self, float: FloatType) -> Packed {
        let (code, check): (&str, &'static str) = match float {
            FloatType::Float16 => ("e", "pps.check_f16"),
            FloatType::Float32 => ("f", "pps.check_f32"),
            FloatType::Float64 => ("d", "pps.check_f64"),
            FloatType::Float128 => unreachable!("an `f128` is packed as its bytes"),
        };
        Packed {
            raw: Some("pps.canonical".to_string()),
            float_check: Some(check),
            ..Packed::new(code, "0.0")
        }
    }

    /// Gets how a value of the `probability` type is packed.
    fn packed_probability(&self, probability: ProbabilityType, codec: &str) -> Packed {
        let code: &str = match probability {
            ProbabilityType::Probability8 => "B",
            ProbabilityType::Probability16 => "H",
            ProbabilityType::Probability32 => "I",
        };
        Packed::converted(code, "0", codec)
    }

    /// Gets how a value of the `time` type is packed.
    fn packed_time(&self, time: TimeType, codec: &str) -> Packed {
        match time {
            TimeType::Date => Packed::decoded("i", codec),
            TimeType::TimeOfDay => Packed::converted("Q", "0", codec),
            TimeType::Nanotime | TimeType::Microtime | TimeType::Millitime | TimeType::Duration => {
                Packed::decoded("q", codec)
            }
        }
    }
}
