use proto_packet_tree::{FloatType, GeneralType, TimeType, TypeTag};

/// A value type whose bytes aren't all valid, so they are checked.
#[must_use]
#[derive(Copy, Clone, Eq, PartialEq, Hash, Debug)]
pub(crate) enum ValueCheck {
    /// An `f32`, whose NaNs & zeros are normalized.
    Float32,

    /// An `f64`, whose NaNs & zeros are normalized.
    Float64,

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
    /// - A value type whose bytes are all valid has no check, & neither does any other type.
    pub(crate) const fn of(type_tag: &TypeTag) -> Option<Self> {
        match type_tag {
            TypeTag::Float(FloatType::Float32) => Some(Self::Float32),
            TypeTag::Float(FloatType::Float64) => Some(Self::Float64),
            TypeTag::General(GeneralType::Character) => Some(Self::Char),
            TypeTag::Time(TimeType::TimeOfDay) => Some(Self::TimeOfDay),
            TypeTag::General(
                GeneralType::Boolean
                | GeneralType::Uuid
                | GeneralType::String
                | GeneralType::Bitset,
            )
            | TypeTag::Time(
                TimeType::Nanotime
                | TimeType::Microtime
                | TimeType::Millitime
                | TimeType::Date
                | TimeType::Duration,
            )
            | TypeTag::Integer(_)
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

    /// Gets the name of the check in the runtime. (ex: `check_f32`)
    pub(crate) const fn name(self) -> &'static str {
        match self {
            Self::Float32 => "check_f32",
            Self::Float64 => "check_f64",
            Self::Char => "check_char",
            Self::TimeOfDay => "check_time_of_day",
        }
    }

    /// Gets the type tag of the value type.
    pub(crate) const fn type_tag(self) -> TypeTag {
        match self {
            Self::Float32 => TypeTag::Float(FloatType::Float32),
            Self::Float64 => TypeTag::Float(FloatType::Float64),
            Self::Char => TypeTag::General(GeneralType::Character),
            Self::TimeOfDay => TypeTag::Time(TimeType::TimeOfDay),
        }
    }
}
