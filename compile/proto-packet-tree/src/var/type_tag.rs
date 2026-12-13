use crate::{
    FixedType, FloatType, GeneralType, IntegerType, ProbabilityType, QualifiedName, TimeType,
};
use std::num::NonZeroU32;

/// The type of a value.
#[must_use]
#[derive(Clone, Eq, PartialEq, Hash, Debug)]
pub enum TypeTag {
    /// A general type.
    General(GeneralType),

    /// An integer type.
    Integer(IntegerType),

    /// A float type.
    Float(FloatType),

    /// A fixed-point decimal type.
    Fixed(FixedType),

    /// A probability type.
    Probability(ProbabilityType),

    /// A time type.
    Time(TimeType),

    /// A named type.
    Named(QualifiedName),

    /// A dynamically sized list of the `base` type.
    List {
        /// The base type.
        base: Box<TypeTag>,
    },

    /// A fixed-size list of the `base` type.
    Array {
        /// The number of elements.
        len: NonZeroU32,

        /// The base type.
        base: Box<TypeTag>,
    },

    /// A set of the `base` type.
    Set {
        /// The base type.
        base: Box<TypeTag>,
    },

    /// A map of the `key` type to the `value` type.
    Map {
        /// The type of a key.
        key: Box<TypeTag>,

        /// The type of a value.
        value: Box<TypeTag>,
    },

    /// An optional value of the `base` type.
    Option {
        /// The base type.
        base: Box<TypeTag>,
    },
}

impl TypeTag {
    //! Construction

    /// Creates a `Map` of the `key` type to the `value` type.
    pub fn map(key: Self, value: Self) -> Self {
        Self::Map {
            key: Box::new(key),
            value: Box::new(value),
        }
    }
}

impl From<GeneralType> for TypeTag {
    fn from(general: GeneralType) -> Self {
        Self::General(general)
    }
}

impl From<IntegerType> for TypeTag {
    fn from(integer: IntegerType) -> Self {
        Self::Integer(integer)
    }
}

impl From<FloatType> for TypeTag {
    fn from(float: FloatType) -> Self {
        Self::Float(float)
    }
}

impl From<FixedType> for TypeTag {
    fn from(fixed: FixedType) -> Self {
        Self::Fixed(fixed)
    }
}

impl From<ProbabilityType> for TypeTag {
    fn from(probability: ProbabilityType) -> Self {
        Self::Probability(probability)
    }
}

impl From<TimeType> for TypeTag {
    fn from(time: TimeType) -> Self {
        Self::Time(time)
    }
}

impl From<QualifiedName> for TypeTag {
    fn from(name: QualifiedName) -> Self {
        Self::Named(name)
    }
}

impl TypeTag {
    //! Conversions

    /// Converts the type tag to a list of itself.
    pub fn to_list(self) -> Self {
        Self::List {
            base: Box::new(self),
        }
    }

    /// Converts the type tag to an array of the `len` of itself.
    pub fn to_array(self, len: NonZeroU32) -> Self {
        Self::Array {
            len,
            base: Box::new(self),
        }
    }

    /// Converts the type tag to a set of itself.
    pub fn to_set(self) -> Self {
        Self::Set {
            base: Box::new(self),
        }
    }

    /// Converts the type tag to an option of itself.
    pub fn to_option(self) -> Self {
        Self::Option {
            base: Box::new(self),
        }
    }
}
