use std::fmt::{Display, Formatter};

/// A fixed-point decimal type, which is an integer `n` of `n / 10^scale`. (ex: `fixed<10, 2>`)
///
/// # Note
/// - The integer has at most `precision` digits.
/// - It is an `i64` when the precision is at most 18, and an `i128` when it is more.
#[must_use]
#[derive(Copy, Clone, Ord, PartialOrd, Eq, PartialEq, Hash, Debug)]
pub struct FixedType {
    precision: u8,
    scale: u8,
}

impl FixedType {
    //! Constants

    /// The name of the type.
    pub const NAME: &'static str = "fixed";

    /// The description of the type.
    pub const DESCRIPTION: &'static str =
        "A decimal of `P` digits, `S` of them after the point. (i64, or i128 past 18 digits)";

    /// The most digits of an `i64` fixed-point decimal.
    pub const MAX_I64_PRECISION: u8 = 18;

    /// The most digits of any fixed-point decimal.
    pub const MAX_PRECISION: u8 = 38;
}

impl FixedType {
    //! Construction

    /// Creates a new fixed-point type with the `precision` and the `scale`.
    ///
    /// Returns `None` unless `1 <= precision <= 38` and `scale <= precision`.
    #[must_use]
    pub const fn new(precision: u8, scale: u8) -> Option<Self> {
        if precision >= 1 && precision <= Self::MAX_PRECISION && scale <= precision {
            Some(Self { precision, scale })
        } else {
            None
        }
    }
}

impl FixedType {
    //! Properties

    /// Gets the number of digits.
    #[must_use]
    pub const fn precision(self) -> u8 {
        self.precision
    }

    /// Gets the number of digits after the point.
    #[must_use]
    pub const fn scale(self) -> u8 {
        self.scale
    }

    /// Checks if the integer is an `i64`, which it is when the precision is at most 18.
    #[must_use]
    pub const fn is_i64(self) -> bool {
        self.precision <= Self::MAX_I64_PRECISION
    }

    /// Gets the size of the integer in bytes.
    #[must_use]
    pub const fn size(self) -> usize {
        if self.is_i64() { 8 } else { 16 }
    }
}

impl Display for FixedType {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}<{}, {}>", Self::NAME, self.precision, self.scale)
    }
}
