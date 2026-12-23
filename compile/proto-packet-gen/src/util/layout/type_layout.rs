use crate::ProjectLayout;
use proto_packet_tree::{FloatType, GeneralType, IntegerType, ProbabilityType, TimeType, TypeTag};
use std::num::NonZeroU32;

/// The layout of a type in a struct.
#[must_use]
#[derive(Copy, Clone, Eq, PartialEq, Hash, Debug)]
pub enum TypeLayout {
    /// A fixed-size type, stored in whole bytes of the header.
    Bytes {
        /// The number of bytes.
        size: usize,
    },

    /// A type stored as a bit of the header.
    Bit,

    /// A variable-size type, stored as an entry of the tail.
    Tail,
}

impl TypeLayout {
    //! Constants

    /// The size of an enum, as the `u16` of its tag number.
    pub const ENUM_SIZE: usize = 2;
}

impl TypeLayout {
    //! Construction

    /// Creates the layout of the `type_tag` in the project with the `project_layout`.
    ///
    /// # Note
    /// - A struct is in the header when it is fixed-size, and in the tail when it isn't.
    /// - A list, a set or a map is in the tail.
    /// - An array is in the header when its elements are fixed-size, and in the tail otherwise.
    /// - An option is in the header when its base type is fixed-size, and in the tail otherwise.
    pub fn new(project_layout: &ProjectLayout, type_tag: &TypeTag) -> Self {
        match type_tag {
            TypeTag::Named(name) => match project_layout.fixed_size(name.to_ref()) {
                Some(size) => Self::bytes(size),
                None => Self::Tail,
            },
            TypeTag::List { .. } | TypeTag::Set { .. } | TypeTag::Map { .. } => Self::Tail,
            TypeTag::Array { len, base } => Self::array(project_layout, *len, base),
            TypeTag::Option { base } => Self::option(project_layout, base),
            TypeTag::General(general) => Self::general(*general),
            TypeTag::Integer(integer) => Self::bytes(Self::integer_size(*integer)),
            TypeTag::Float(float) => Self::bytes(Self::float_size(*float)),
            TypeTag::Fixed(fixed) => Self::bytes(fixed.size()),
            TypeTag::Probability(probability) => Self::bytes(Self::probability_size(*probability)),
            TypeTag::Time(time) => Self::bytes(Self::time_size(*time)),
        }
    }

    /// Creates the layout of an array of the `len` of the `base` type.
    ///
    /// # Note
    /// - An array of fixed-size elements is in the header. The elements are back to back.
    /// - An array of `bool` elements is in the header. Each element is a bit, 8 to a byte.
    /// - An array of variable-size elements is in the tail.
    fn array(project_layout: &ProjectLayout, len: NonZeroU32, base: &TypeTag) -> Self {
        match Self::new(project_layout, base) {
            Self::Bytes { size } => Self::bytes(size.saturating_mul(len.get() as usize)),
            Self::Bit => Self::bytes((len.get() as usize).div_ceil(8)),
            Self::Tail => Self::Tail,
        }
    }

    /// Creates the layout of an option of the `base` type.
    ///
    /// # Note
    /// - An option of an enum or a variant is stored as its base type.
    /// - An absent enum is zeros and an absent variant is no bytes, and a present one never is.
    /// - Any other option has a presence byte before its base type.
    /// - An absent value is the presence byte and then zeros, or only the presence byte.
    /// - A `bool` is a byte here, not a bit.
    pub(crate) fn option(project_layout: &ProjectLayout, base: &TypeTag) -> Self {
        let layout: Self = Self::new(project_layout, base);
        if project_layout.is_never_zero(base) {
            return layout;
        }
        match layout.value_size() {
            Some(size) => Self::bytes(size.saturating_add(1)),
            None => Self::Tail,
        }
    }

    /// Creates the layout of the `general` type.
    const fn general(general: GeneralType) -> Self {
        match (general, Self::general_size(general)) {
            (GeneralType::Boolean, _) => Self::Bit,
            (_, Some(size)) => Self::bytes(size),
            (_, None) => Self::Tail,
        }
    }

    /// Creates the layout of a fixed-size type with the `size`.
    const fn bytes(size: usize) -> Self {
        Self::Bytes { size }
    }
}

impl TypeLayout {
    //! Properties

    /// Gets the size of a value of the type standing alone, if it is fixed-size.
    ///
    /// # Note
    /// - A `bool` is a byte, since it is only a bit in the header of a struct.
    #[must_use]
    pub const fn value_size(self) -> Option<usize> {
        match self {
            Self::Bytes { size } => Some(size),
            Self::Bit => Some(1),
            Self::Tail => None,
        }
    }

    /// Gets the size of the `type_tag` standing alone in `u64` bytes, if it is fixed-size.
    ///
    /// # Note
    /// - A size too large for a `u64` stays at `u64::MAX`, which is above `u32::MAX` on every host.
    /// - A `bool` is a byte here, since it is only a bit in the header of a struct.
    #[must_use]
    pub fn value_size_u64(project_layout: &ProjectLayout, type_tag: &TypeTag) -> Option<u64> {
        match type_tag {
            TypeTag::Named(name) => project_layout.fixed_size_u64(name.to_ref()),
            TypeTag::List { .. } | TypeTag::Set { .. } | TypeTag::Map { .. } => None,
            TypeTag::Array { len, base } => {
                if matches!(base.as_ref(), TypeTag::General(GeneralType::Boolean)) {
                    Some(u64::from(len.get()).div_ceil(8))
                } else {
                    Self::value_size_u64(project_layout, base)
                        .map(|size: u64| size.saturating_mul(u64::from(len.get())))
                }
            }
            TypeTag::Option { base } => {
                let size: u64 = Self::value_size_u64(project_layout, base)?;
                if project_layout.is_never_zero(base) {
                    Some(size)
                } else {
                    Some(size.saturating_add(1))
                }
            }
            TypeTag::General(GeneralType::Boolean) => Some(1),
            TypeTag::General(general) => {
                Self::general_size(*general).map(|size: usize| size as u64)
            }
            TypeTag::Integer(integer) => Some(Self::integer_size(*integer) as u64),
            TypeTag::Float(float) => Some(Self::float_size(*float) as u64),
            TypeTag::Fixed(fixed) => Some(fixed.size() as u64),
            TypeTag::Probability(probability) => Some(Self::probability_size(*probability) as u64),
            TypeTag::Time(time) => Some(Self::time_size(*time) as u64),
        }
    }
}

impl TypeLayout {
    //! Sizes

    /// Gets the size of the `general` type in whole bytes.
    ///
    /// # Note
    /// - A `bool` is a bit, and a string, a bitset or a `bigint` is variable-size, so they have
    ///   none.
    #[must_use]
    pub const fn general_size(general: GeneralType) -> Option<usize> {
        match general {
            GeneralType::Uuid => Some(16),
            GeneralType::Character => Some(4),
            GeneralType::Boolean
            | GeneralType::String
            | GeneralType::Bitset
            | GeneralType::BigInt => None,
        }
    }

    /// Gets the size of the `integer` type.
    #[must_use]
    pub const fn integer_size(integer: IntegerType) -> usize {
        match integer {
            IntegerType::UnsignedInt8 | IntegerType::SignedInt8 => 1,
            IntegerType::UnsignedInt16 | IntegerType::SignedInt16 => 2,
            IntegerType::UnsignedInt32 | IntegerType::SignedInt32 => 4,
            IntegerType::UnsignedInt64 | IntegerType::SignedInt64 => 8,
            IntegerType::UnsignedInt128 | IntegerType::SignedInt128 => 16,
        }
    }

    /// Gets the size of the `float` type.
    #[must_use]
    pub const fn float_size(float: FloatType) -> usize {
        match float {
            FloatType::Float16 => 2,
            FloatType::Float32 => 4,
            FloatType::Float64 => 8,
            FloatType::Float128 => 16,
        }
    }

    /// Gets the size of the `probability` type.
    #[must_use]
    pub const fn probability_size(probability: ProbabilityType) -> usize {
        match probability {
            ProbabilityType::Probability8 => 1,
            ProbabilityType::Probability16 => 2,
            ProbabilityType::Probability32 => 4,
        }
    }

    /// Gets the size of the `time` type.
    ///
    /// # Note
    /// - A `date` is an `i32` of days, and a `timeofday` is a `u64` of nanoseconds.
    /// - Every other time type is an `i64`.
    #[must_use]
    pub const fn time_size(time: TimeType) -> usize {
        match time {
            TimeType::Date => 4,
            TimeType::Nanotime
            | TimeType::Microtime
            | TimeType::Millitime
            | TimeType::Duration
            | TimeType::TimeOfDay => 8,
        }
    }
}
