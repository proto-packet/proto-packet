use std::fmt::{Display, Formatter};

/// A fixed-point decimal type, which is an integer `n` of `n / 10^scale`. (ex: `fixed<10, 2>`)
///
/// # Note
/// - The integer has at most `precision` digits.
/// - It is an `i64` up to 18 digits. Above 18 digits it is an `i128`.
#[must_use]
#[derive(Copy, Clone, Eq, PartialEq, Hash, Debug)]
pub struct FixedType {
    precision: u8,
    scale: u8,
}

impl FixedType {
    //! Constants

    /// The name of the type.
    pub const NAME: &'static str = "fixed";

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
    fn rejects_digits_out_of_range() {
        let test_cases: [(u8, u8); 6] = [(0, 0), (1, 2), (18, 19), (38, 39), (39, 0), (39, 39)];
        for (precision, scale) in test_cases {
            assert_eq!(
                FixedType::new(precision, scale),
                None,
                "{precision} {scale}"
            );
        }
    }

    #[test]
    fn is_an_i64_up_to_18_digits() {
        let test_cases: [(u8, u8, bool); 9] = [
            (1, 0, true),
            (1, 1, true),
            (10, 2, true),
            (18, 0, true),
            (18, 18, true),
            (19, 0, false),
            (19, 19, false),
            (38, 0, false),
            (38, 38, false),
        ];
        for (precision, scale, is_i64) in test_cases {
            let fixed: FixedType = FixedType::new(precision, scale).expect("the type is valid");
            assert_eq!(fixed.precision(), precision, "{fixed}");
            assert_eq!(fixed.scale(), scale, "{fixed}");
            assert_eq!(fixed.is_i64(), is_i64, "{fixed}");
            assert_eq!(fixed.size(), if is_i64 { 8 } else { 16 }, "{fixed}");
            assert_eq!(fixed.to_string(), format!("fixed<{precision}, {scale}>"));
        }
    }
}
