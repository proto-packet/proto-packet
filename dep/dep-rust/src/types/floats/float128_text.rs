use crate::Error;
use crate::types::Float128;
use crate::types::{BigUint, Decimal};
use std::cmp::Ordering;
use std::str::FromStr;

impl Float128 {
    //! Text
    //!
    //! The text of a float is its shortest decimal that is read back as the float.
    //! The math is exact, with integers of any size, so it is slow but never wrong.

    /// The most significant digits any float needs to be read back as itself.
    const MAX_DIGITS: u32 = 36;

    /// The text of the NaN.
    const NAN_TEXT: &'static str = "NaN";

    /// The text of positive infinity.
    const INFINITY_TEXT: &'static str = "Infinity";

    /// The text of negative infinity.
    const NEG_INFINITY_TEXT: &'static str = "-Infinity";

    /// Gets the text of the float.
    ///
    /// # Note
    /// - A finite float is laid out like the text of an `f64` in JSON. (ex: `0.1`, `1.5e+300`)
    /// - The NaN is `NaN`, & infinities are `Infinity` & `-Infinity`.
    #[must_use]
    pub fn to_text(self) -> String {
        match self.parts() {
            None if self.is_nan() => Self::NAN_TEXT.to_string(),
            None if self.is_sign_negative() => Self::NEG_INFINITY_TEXT.to_string(),
            None => Self::INFINITY_TEXT.to_string(),
            Some((significand, bit_exp)) => self.shortest(significand, bit_exp).to_text(),
        }
    }

    /// Gets the shortest decimal of the float of the `significand` & the `bit_exp`.
    fn shortest(self, significand: u128, bit_exp: i32) -> Decimal {
        let negative: bool = self.is_sign_negative();
        if significand == 0 {
            return Decimal::new(false, &[], 0);
        }
        let top: f64 = f64::from(127 - significand.leading_zeros() as i32 + bit_exp);
        let mut sci_exp: i64 = (top * std::f64::consts::LOG10_2).floor() as i64;
        let mut decimal: Decimal = Decimal::new(negative, &[], 0);
        for len in 1..=Self::MAX_DIGITS {
            let (digits, exp): (u128, i64) =
                Self::round_to_digits(significand, bit_exp, len, &mut sci_exp);
            decimal = Decimal::new(negative, digits.to_string().as_bytes(), exp);
            if Self::from_decimal(&decimal) == self {
                break;
            }
        }
        decimal
    }

    /// Rounds `significand * 2^bit_exp` to the `len` digits, with ties to even.
    ///
    /// # Note
    /// - The `sci_exp` is a guess of the exponent of the first digit, which is fixed in place.
    /// - The result is the digits & the exponent of `10` they are multiplied by.
    fn round_to_digits(
        significand: u128,
        bit_exp: i32,
        len: u32,
        sci_exp: &mut i64,
    ) -> (u128, i64) {
        let min: u128 = 10u128.pow(len - 1);
        let max: u128 = 10u128.pow(len);
        loop {
            let exp: i64 = *sci_exp - i64::from(len) + 1;
            let (mut num, den): (BigUint, BigUint) = Self::scaled(significand, bit_exp, -exp);
            let digits: u128 = num.div_rem(&den);
            if digits >= max {
                *sci_exp += 1;
            } else if digits < min {
                *sci_exp -= 1;
            } else {
                let digits: u128 = digits + u128::from(Self::is_round_up(num, &den, digits));
                return if digits == max {
                    *sci_exp += 1;
                    (min, exp + 1)
                } else {
                    (digits, exp)
                };
            }
        }
    }

    /// Gets `significand * 2^bit_exp * 10^scale` as a numerator & a denominator.
    fn scaled(significand: u128, bit_exp: i32, scale: i64) -> (BigUint, BigUint) {
        let mut num: BigUint = BigUint::from_u128(significand);
        let mut den: BigUint = BigUint::from_u128(1);
        if bit_exp >= 0 {
            num.shl(bit_exp as u64);
        } else {
            den.shl(u64::from(bit_exp.unsigned_abs()));
        }
        if scale >= 0 {
            num.mul_pow10(scale as u32);
        } else {
            den.mul_pow10(scale.unsigned_abs() as u32);
        }
        (num, den)
    }

    /// Checks if the `quotient` with the remainder `rest` of a division by `den` rounds up.
    ///
    /// # Note
    /// - A tie rounds to the even quotient.
    fn is_round_up(mut rest: BigUint, den: &BigUint, quotient: u128) -> bool {
        rest.shl(1);
        match rest.cmp(den) {
            Ordering::Less => false,
            Ordering::Equal => quotient & 1 == 1,
            Ordering::Greater => true,
        }
    }
}

impl Float128 {
    //! Parsing

    /// The largest exponent of the first digit of a finite float.
    const MAX_SCI_EXP: i64 = 4932;

    /// The exponent of the first digit below which a float is 0. (half of `2^-16494` is `3e-4966`)
    const MIN_SCI_EXP: i64 = -4967;

    /// Parses the `text` of a float.
    ///
    /// # Note
    /// - The text is a decimal number, `NaN`, `Infinity` or `-Infinity`. (ex: `-1.25e-3`)
    /// - The float is the nearest to the number, with ties to even.
    /// - A number past the largest float is infinite.
    /// - A number with more than 1000 significant digits is rejected.
    #[must_use]
    pub fn from_text(text: &str) -> Option<Self> {
        match text {
            Self::NAN_TEXT => Some(Self::NAN),
            Self::INFINITY_TEXT => Some(Self::INFINITY),
            Self::NEG_INFINITY_TEXT => Some(Self::NEG_INFINITY),
            _ => Decimal::parse(text).map(|decimal: Decimal| Self::from_decimal(&decimal)),
        }
    }

    /// Gets the float nearest to the `decimal`, with ties to even.
    fn from_decimal(decimal: &Decimal) -> Self {
        let sign: u128 = u128::from(decimal.is_negative()) << 127;
        let magnitude: u128 = if decimal.is_zero() || decimal.sci_exp() < Self::MIN_SCI_EXP {
            0
        } else if decimal.sci_exp() > Self::MAX_SCI_EXP {
            Self::EXP_MASK
        } else {
            Self::nearest_magnitude(decimal)
        };
        Self::from_bits_normalized(sign | magnitude)
    }

    /// Gets the bits of the magnitude nearest to the `decimal`, which is in the range of a float.
    fn nearest_magnitude(decimal: &Decimal) -> u128 {
        let mut num: BigUint = decimal.to_big_uint();
        let mut den: BigUint = BigUint::from_u128(1);
        if decimal.exp() >= 0 {
            num.mul_pow10(decimal.exp() as u32);
        } else {
            den.mul_pow10(decimal.exp().unsigned_abs() as u32);
        }
        let top: u32 = Self::FRACTION_BITS;
        let mut bit_exp: i64 = num.bit_len() as i64 - den.bit_len() as i64 - i64::from(top);
        loop {
            bit_exp = bit_exp.max(i64::from(Self::MIN_BIT_EXP));
            let (mut rest, den): (BigUint, BigUint) = Self::shifted(&num, &den, bit_exp);
            let quotient: u128 = rest.div_rem(&den);
            if quotient >> (top + 1) != 0 {
                bit_exp += 1;
            } else if quotient >> top == 0 && bit_exp > i64::from(Self::MIN_BIT_EXP) {
                bit_exp -= 1;
            } else {
                let quotient: u128 = quotient + u128::from(Self::is_round_up(rest, &den, quotient));
                return Self::magnitude_bits(quotient, bit_exp);
            }
        }
    }

    /// Gets `num / 2^bit_exp` as a numerator & a denominator.
    fn shifted(num: &BigUint, den: &BigUint, bit_exp: i64) -> (BigUint, BigUint) {
        let mut num: BigUint = num.clone();
        let mut den: BigUint = den.clone();
        if bit_exp >= 0 {
            den.shl(bit_exp as u64);
        } else {
            num.shl(bit_exp.unsigned_abs());
        }
        (num, den)
    }

    /// Gets the bits of the magnitude `significand * 2^bit_exp`.
    ///
    /// # Note
    /// - The `significand` is less than `2^113`, or is `2^113` from rounding up.
    /// - A normal `significand` has its 113th bit, which adds 1 to the exponent bits.
    fn magnitude_bits(significand: u128, bit_exp: i64) -> u128 {
        let exp: i64 = if significand >> Self::FRACTION_BITS != 0 {
            bit_exp - i64::from(Self::MIN_BIT_EXP)
        } else {
            0
        };
        let bits: u128 = ((exp as u128) << Self::FRACTION_BITS) + significand;
        bits.min(Self::EXP_MASK)
    }
}

impl FromStr for Float128 {
    type Err = Error;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        Self::from_text(text).ok_or(Error::InvalidFloat)
    }
}
