use core::fmt::{Display, Formatter};

/// An error reading or writing an encoded value.
#[must_use]
#[non_exhaustive]
#[derive(Copy, Clone, Eq, PartialEq, Hash, Debug)]
pub enum Error {
    /// There were not enough bytes.
    TooShort {
        /// The expected number of bytes.
        expected: usize,

        /// The number of bytes.
        actual: usize,
    },

    /// There were too many bytes.
    TooLong {
        /// The expected number of bytes.
        expected: usize,

        /// The number of bytes.
        actual: usize,
    },

    /// A value, or an end in it, is more than `u32::MAX` bytes.
    TooLarge,

    /// An unused bit is not 0, or a bitset doesn't end with its 1 bit.
    InvalidBitPadding,

    /// An end is before the start of its element, or past the bytes.
    InvalidEnd,

    /// A string is not valid UTF-8.
    InvalidUtf8,

    /// A char is not a Unicode scalar value. (`0x0` to `0xD7FF` or `0xE000` to `0x10FFFF`)
    InvalidChar,

    /// A float is `-0.0`, or a NaN with the wrong bits.
    InvalidFloat,

    /// A time of day is not less than a day.
    InvalidTimeOfDay,

    /// A `fixed<P, S>` has more than `P` digits.
    InvalidFixed,

    /// A `bigint` has more bytes than the fewest bytes of its integer.
    InvalidBigInt,

    /// An absent optional value is not zeros or not empty, or a presence byte is not 0 or 1.
    InvalidOptional,

    /// A `bool` element of a list is not 0 or 1.
    InvalidBool,

    /// The length of a list does not fit its elements, or its count is 0.
    InvalidList,

    /// The keys and the values of a map do not match, or its keys are not strictly increasing.
    InvalidMap,

    /// The elements of a set are not strictly increasing.
    InvalidSet,

    /// A message has bytes but no fields, or its high tags are not strictly increasing from 65.
    InvalidMessage,

    /// An enum is 0, which is never a tag number.
    InvalidEnum,

    /// The tag of a variant is 0, which is never a tag number.
    InvalidVariant,

    /// A value nests more than [MAX_NESTED_LEVELS](crate::io::MAX_NESTED_LEVELS) levels.
    NestedTooDeep,

    /// An index is past the last element of a list or an array, or the array is absent.
    IndexOutOfRange,
}

impl Display for Error {
    fn fmt(&self, f: &mut Formatter<'_>) -> core::fmt::Result {
        match self {
            Self::TooShort { expected, actual } => {
                write!(f, "expected at least {expected} bytes, got {actual}")
            }
            Self::TooLong { expected, actual } => {
                write!(f, "expected {expected} bytes, got {actual}")
            }
            Self::TooLarge => f.write_str("too large"),
            Self::InvalidBitPadding => f.write_str("invalid bit padding"),
            Self::InvalidEnd => f.write_str("invalid end"),
            Self::InvalidUtf8 => f.write_str("invalid UTF-8"),
            Self::InvalidChar => f.write_str("invalid char"),
            Self::InvalidTimeOfDay => f.write_str("invalid time of day"),
            Self::InvalidFloat => f.write_str("invalid float"),
            Self::InvalidFixed => f.write_str("invalid fixed"),
            Self::InvalidBigInt => f.write_str("invalid bigint"),
            Self::InvalidOptional => f.write_str("invalid optional"),
            Self::InvalidBool => f.write_str("invalid bool"),
            Self::InvalidList => f.write_str("invalid list"),
            Self::InvalidMap => f.write_str("invalid map"),
            Self::InvalidSet => f.write_str("invalid set"),
            Self::InvalidMessage => f.write_str("invalid message"),
            Self::InvalidEnum => f.write_str("invalid enum"),
            Self::InvalidVariant => f.write_str("invalid variant"),
            Self::NestedTooDeep => f.write_str("too many nested levels"),
            Self::IndexOutOfRange => f.write_str("the index is past the last element"),
        }
    }
}

impl core::error::Error for Error {}
