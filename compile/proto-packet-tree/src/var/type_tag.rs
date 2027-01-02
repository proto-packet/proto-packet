use crate::{
    FixedType, FloatType, GeneralType, IntegerType, ModNameRef, ProbabilityType, QualifiedName,
    TimeType,
};
use std::fmt::{Display, Formatter};
use std::num::NonZeroU32;

/// The type of a value.
#[must_use]
#[derive(Clone, Ord, PartialOrd, Eq, PartialEq, Hash, Debug)]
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
    //! Mounts

    /// Gets the type tag in a dependency that is mounted on the `mount`.
    ///
    /// Returns `None` when a named type has no mod path.
    #[must_use]
    pub fn to_mounted(&self, mount: ModNameRef<'_>) -> Option<Self> {
        match self {
            Self::Named(name) => Some(Self::Named(name.to_mounted(mount)?)),
            Self::List { base } => Some(base.to_mounted(mount)?.to_list()),
            Self::Array { len, base } => Some(base.to_mounted(mount)?.to_array(*len)),
            Self::Set { base } => Some(base.to_mounted(mount)?.to_set()),
            Self::Map { key, value } => {
                Some(Self::map(key.to_mounted(mount)?, value.to_mounted(mount)?))
            }
            Self::Option { base } => Some(base.to_mounted(mount)?.to_option()),
            Self::General(_)
            | Self::Integer(_)
            | Self::Float(_)
            | Self::Fixed(_)
            | Self::Probability(_)
            | Self::Time(_) => Some(self.clone()),
        }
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

impl Display for TypeTag {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::General(general) => Display::fmt(general, f),
            Self::Integer(integer) => Display::fmt(integer, f),
            Self::Float(float) => Display::fmt(float, f),
            Self::Fixed(fixed) => Display::fmt(fixed, f),
            Self::Probability(probability) => Display::fmt(probability, f),
            Self::Time(time) => Display::fmt(time, f),
            Self::Named(name) => Display::fmt(name, f),
            Self::List { base } => write!(f, "[]{base}"),
            Self::Array { len, base } => write!(f, "[{len}]{base}"),
            Self::Set { base } => write!(f, "set<{base}>"),
            Self::Map { key, value } => write!(f, "map<{key}, {value}>"),
            Self::Option { base } => write!(f, "option<{base}>"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ModName;

    #[test]
    fn to_mounted_requires_mod_path() {
        let mount: ModName = ModName::new("core").unwrap();
        let qualified: TypeTag =
            TypeTag::from(QualifiedName::new("money.Amount").unwrap()).to_list();
        let unqualified: TypeTag = TypeTag::from(QualifiedName::new("Amount").unwrap()).to_list();
        let primitive: TypeTag = TypeTag::from(GeneralType::Boolean);

        assert_eq!(
            qualified.to_mounted(mount.to_ref()),
            Some(TypeTag::from(QualifiedName::new("core.money.Amount").unwrap()).to_list())
        );
        assert_eq!(unqualified.to_mounted(mount.to_ref()), None);
        assert_eq!(primitive.to_mounted(mount.to_ref()), Some(primitive));
    }

    #[test]
    fn display_and_ord_cover_primitives_and_containers() {
        assert_eq!(GeneralType::Boolean.to_string(), "bool");
        assert_eq!(IntegerType::UnsignedInt8.to_string(), "u8");
        assert_eq!(FloatType::Float64.to_string(), "f64");
        assert_eq!(ProbabilityType::Probability16.to_string(), "p16");
        assert_eq!(TimeType::Duration.to_string(), "duration");

        let fixed: FixedType = FixedType::new(10, 2).unwrap();
        let named: TypeTag = TypeTag::from(QualifiedName::new("money.Amount").unwrap());
        let nested: TypeTag = TypeTag::map(
            TypeTag::from(GeneralType::String),
            TypeTag::from(fixed)
                .to_array(NonZeroU32::new(3).unwrap())
                .to_list()
                .to_set()
                .to_option(),
        );
        assert_eq!(named.to_string(), "money.Amount");
        assert_eq!(
            nested.to_string(),
            "map<string, option<set<[][3]fixed<10, 2>>>>"
        );

        let mut tags: Vec<TypeTag> = vec![
            TypeTag::from(TimeType::Date),
            TypeTag::from(GeneralType::Boolean),
            TypeTag::from(IntegerType::SignedInt8),
            TypeTag::from(IntegerType::UnsignedInt8),
        ];
        tags.sort();
        assert_eq!(
            tags,
            vec![
                TypeTag::from(GeneralType::Boolean),
                TypeTag::from(IntegerType::UnsignedInt8),
                TypeTag::from(IntegerType::SignedInt8),
                TypeTag::from(TimeType::Date),
            ]
        );
    }

    #[test]
    fn primitive_type_enums_round_trip() {
        for general in GeneralType::ALL {
            assert_eq!(GeneralType::from_name(general.name()), Some(*general));
            assert_eq!(general.to_string(), general.name());
            assert!(!general.description().is_empty());
        }
        assert_eq!(GeneralType::from_name("unknown"), None);

        for integer in IntegerType::ALL {
            assert_eq!(IntegerType::from_name(integer.name()), Some(*integer));
            assert_eq!(integer.to_string(), integer.name());
            assert!(!integer.description().is_empty());
        }
        assert_eq!(IntegerType::from_name("u256"), None);

        for float in FloatType::ALL {
            assert_eq!(FloatType::from_name(float.name()), Some(*float));
            assert_eq!(float.to_string(), float.name());
            assert!(!float.description().is_empty());
        }
        assert_eq!(FloatType::from_name("f8"), None);

        for probability in ProbabilityType::ALL {
            assert_eq!(
                ProbabilityType::from_name(probability.name()),
                Some(*probability)
            );
            assert_eq!(probability.to_string(), probability.name());
            assert!(!probability.description().is_empty());
        }
        assert_eq!(ProbabilityType::from_name("p64"), None);

        for time in TimeType::ALL {
            assert_eq!(TimeType::from_name(time.name()), Some(*time));
            assert_eq!(time.to_string(), time.name());
            assert!(!time.description().is_empty());
        }
        assert_eq!(TimeType::from_name("year"), None);
    }
}
