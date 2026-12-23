use proto_packet_tree::{FixedType, FloatType, GeneralType, TimeType, TypeTag};

/// A value type whose bytes aren't all valid, so they are checked.
#[must_use]
#[derive(Copy, Clone, Eq, PartialEq, Hash, Debug)]
pub(crate) enum ValueCheck {
    /// An `f16`, whose NaNs and zeros are normalized.
    Float16,

    /// An `f32`, whose NaNs and zeros are normalized.
    Float32,

    /// An `f64`, whose NaNs and zeros are normalized.
    Float64,

    /// An `f128`, whose NaNs and zeros are normalized.
    Float128,

    /// A `fixed<P, S>`, whose integer has at most `P` digits.
    Fixed(FixedType),

    /// A `char`, which is a Unicode scalar value.
    Char,

    /// A `timeofday`, which is less than a day.
    TimeOfDay,
}

impl ValueCheck {
    //! Construction

    /// Gets the check of the value type of the `type_tag`.
    ///
    /// # Note
    /// - A value type whose bytes are all valid has no check, and neither does any other type.
    pub(crate) const fn of(type_tag: &TypeTag) -> Option<Self> {
        match type_tag {
            TypeTag::Float(FloatType::Float16) => Some(Self::Float16),
            TypeTag::Float(FloatType::Float32) => Some(Self::Float32),
            TypeTag::Float(FloatType::Float64) => Some(Self::Float64),
            TypeTag::Float(FloatType::Float128) => Some(Self::Float128),
            TypeTag::Fixed(fixed) => Some(Self::Fixed(*fixed)),
            TypeTag::General(GeneralType::Character) => Some(Self::Char),
            TypeTag::Time(TimeType::TimeOfDay) => Some(Self::TimeOfDay),
            TypeTag::General(
                GeneralType::Boolean
                | GeneralType::Uuid
                | GeneralType::String
                | GeneralType::Bitset
                | GeneralType::BigInt,
            )
            | TypeTag::Time(
                TimeType::Nanotime
                | TimeType::Microtime
                | TimeType::Millitime
                | TimeType::Date
                | TimeType::Duration,
            )
            | TypeTag::Integer(_)
            | TypeTag::Probability(_)
            | TypeTag::Named(_)
            | TypeTag::List { .. }
            | TypeTag::Array { .. }
            | TypeTag::Set { .. }
            | TypeTag::Map { .. }
            | TypeTag::Option { .. } => None,
        }
    }
}

impl ValueCheck {
    //! Properties

    /// Gets the name of the check in the runtime, if it has one of its own. (ex: `check_f32`)
    ///
    /// # Note
    /// - A check without a name of its own is the `check_value` of its type.
    pub(crate) const fn name(self) -> Option<&'static str> {
        match self {
            Self::Float16 => Some("check_f16"),
            Self::Float32 => Some("check_f32"),
            Self::Float64 => Some("check_f64"),
            Self::Float128 => Some("check_f128"),
            Self::Fixed(_) => None,
            Self::Char => Some("check_char"),
            Self::TimeOfDay => Some("check_time_of_day"),
        }
    }
}
