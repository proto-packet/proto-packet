use std::fmt::{Display, Formatter};

/// A fixed-point decimal type, which is an integer `n` of `n / 10^scale`. (ex: `fixed<10, 2>`)
///
/// # Note
/// - The integer has at most `precision` digits.
/// - It is an `i64` up to 18 digits. Above 18 digits it is an `i128`.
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn precision_scale_boundaries_size_and_display() {
        assert_eq!(FixedType::new(0, 0), None);
        assert_eq!(FixedType::new(1, 2), None);
        assert_eq!(FixedType::new(18, 19), None);
        assert_eq!(FixedType::new(38, 39), None);
        assert_eq!(FixedType::new(39, 0), None);
        assert_eq!(FixedType::new(39, 39), None);

        for (precision, scale) in [(1, 0), (1, 1), (10, 2), (18, 0), (18, 18)] {
            let fixed: FixedType = FixedType::new(precision, scale).unwrap();
            assert_eq!(fixed.precision(), precision);
            assert_eq!(fixed.scale(), scale);
            assert!(fixed.is_i64());
            assert_eq!(fixed.size(), 8);
        }

        for (precision, scale) in [(19, 0), (19, 19), (38, 0), (38, 38)] {
            let fixed: FixedType = FixedType::new(precision, scale).unwrap();
            assert_eq!(fixed.precision(), precision);
            assert_eq!(fixed.scale(), scale);
            assert!(!fixed.is_i64());
            assert_eq!(fixed.size(), 16);
        }

        let money: FixedType = FixedType::new(10, 2).unwrap();
        assert_eq!(money.to_string(), "fixed<10, 2>");
        assert!(FixedType::new(10, 1).unwrap() < money);
    }
}
