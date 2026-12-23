use crate::Error;
use crate::types::Float128;
use crate::types::{BigUint, Decimal};
use alloc::string::String;
use alloc::string::ToString;
use alloc::vec::Vec;
use core::cmp::Ordering;
use core::str::FromStr;

impl Float128 {
    //! Text
    //!
    //! The text of a float is its shortest decimal that is read back as the float.
    //! It uses exact interval arithmetic on big integers to extract the shortest digits in one pass.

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
    /// - The NaN is `NaN`, and infinities are `Infinity` and `-Infinity`.
    #[must_use]
    pub fn to_text(self) -> String {
        match self.parts() {
            None if self.is_nan() => Self::NAN_TEXT.to_string(),
            None if self.is_sign_negative() => Self::NEG_INFINITY_TEXT.to_string(),
            None => Self::INFINITY_TEXT.to_string(),
            Some((significand, bit_exp)) => self.shortest(significand, bit_exp).to_text(),
        }
    }

    /// Gets the shortest decimal of the float of the `significand` and the `bit_exp`.
    fn shortest(self, significand: u128, bit_exp: i32) -> Decimal {
        let negative: bool = self.is_sign_negative();
        if significand == 0 {
            return Decimal::new(false, &[], 0);
        }
        let is_even: bool = significand & 1 == 0;
        let asymmetric: bool =
            significand == (1u128 << Self::FRACTION_BITS) && bit_exp > Self::MIN_BIT_EXP;
        let (val_num, d_lo_num, d_hi_num, common_exp): (u128, u128, u128, i32) = if asymmetric {
            (significand << 2, 1, 2, bit_exp - 2)
        } else {
            (significand << 1, 1, 1, bit_exp - 1)
        };

        let hi_num: u128 = val_num + d_hi_num;
        let top_hi: f64 = f64::from(127 - hi_num.leading_zeros() as i32 + common_exp);
        let scaled: f64 = top_hi * core::f64::consts::LOG10_2;
        let trunc: i64 = scaled as i64;
        let mut k: i64 = if (trunc as f64) > scaled {
            trunc - 1
        } else {
            trunc
        };

        let mut r_val: BigUint = BigUint::from_u128(val_num);
        let mut d_lo: BigUint = BigUint::from_u128(d_lo_num);
        let mut d_hi: BigUint = BigUint::from_u128(d_hi_num);
        let mut s: BigUint = BigUint::from_u128(1);
        if common_exp >= 0 {
            let shift: u64 = common_exp as u64;
            r_val.shl(shift);
            d_lo.shl(shift);
            d_hi.shl(shift);
        } else {
            s.shl(u64::from(common_exp.unsigned_abs()));
        }
        if k >= 0 {
            s.mul_pow10(k as u32);
        } else {
            let pow: BigUint = BigUint::pow10(k.unsigned_abs() as u32);
            r_val = r_val.mul(&pow);
            d_lo = d_lo.mul(&pow);
            d_hi = d_hi.mul(&pow);
        }

        loop {
            let mut hi: BigUint = r_val.clone();
            hi.add_assign(&d_hi);
            let mut ten_s: BigUint = s.clone();
            ten_s.mul_add_small(10, 0);
            if hi > ten_s || (is_even && hi == ten_s) {
                s = ten_s;
                k += 1;
            } else if hi < s || (!is_even && hi == s) {
                r_val.mul_add_small(10, 0);
                d_lo.mul_add_small(10, 0);
                d_hi.mul_add_small(10, 0);
                k -= 1;
            } else {
                break;
            }
        }

        let mut digits: Vec<u8> = Vec::with_capacity(36);
        loop {
            let digit: u8 = r_val.div_rem(&s) as u8;
            let low_ok: bool = if is_even { r_val <= d_lo } else { r_val < d_lo };
            let mut hi_rem: BigUint = r_val.clone();
            hi_rem.add_assign(&d_hi);
            let high_ok: bool = if is_even { hi_rem >= s } else { hi_rem > s };
            match (low_ok, high_ok) {
                (false, false) => {
                    digits.push(b'0' + digit);
                    r_val.mul_add_small(10, 0);
                    d_lo.mul_add_small(10, 0);
                    d_hi.mul_add_small(10, 0);
                    k -= 1;
                }
                (true, false) => {
                    digits.push(b'0' + digit);
                    break;
                }
                (false, true) => {
                    digits.push(b'0' + digit + 1);
                    break;
                }
                (true, true) => {
                    r_val.shl(1);
                    let chosen: u8 = match r_val.cmp(&s) {
                        Ordering::Less => digit,
                        Ordering::Greater => digit + 1,
                        Ordering::Equal => digit + (digit & 1),
                    };
                    digits.push(b'0' + chosen);
                    break;
                }
            }
        }
        Decimal::new(negative, digits.as_slice(), k)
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
    /// - Trailing digits past full precision fold into a sticky digit.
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

    /// Gets `num / 2^bit_exp` as a numerator and a denominator.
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
