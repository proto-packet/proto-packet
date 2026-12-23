use crate::types::BigUint;
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

/// A decimal number, which is its `digits` times `10^exp`.
///
/// # Note
/// - The digits are ASCII, with no leading and no trailing zeros, so 0 has no digits.
/// - It is the text of a number that is too precise for an `f64`. (ex: an `f128`)
#[must_use]
#[derive(Clone, Eq, PartialEq, Debug)]
pub(crate) struct Decimal {
    negative: bool,
    digits: Vec<u8>,
    exp: i64,
}

impl Decimal {
    //! Constants

    /// The maximum number of exact significant digits retained before sticky truncation.
    ///
    /// # Note
    /// - Every exact IEEE 754 binary128 midpoint has at most 11,564 significant digits.
    /// - Keeping extra digits plus a sticky `'1'` preserves exact ties-to-even rounding.
    const MAX_DIGITS: usize = 11_600;

    /// The largest exponent of a parsed number, which any larger one is clamped to.
    ///
    /// # Note
    /// - No float type has a value near this, so a clamped number is still 0 or infinite.
    const MAX_EXP: i64 = 1_000_000;

    /// The bound on the raw parsed exponent before adding the decimal-point shift.
    const MAX_RAW_EXP: i128 = 1_000_000_000_000;
}

impl Decimal {
    //! Construction

    /// Creates the decimal of the `digits` times `10^exp`.
    ///
    /// # Note
    /// - The `digits` must be ASCII digits, and zeros at either end are removed.
    pub(crate) fn new(negative: bool, digits: &[u8], exp: i64) -> Self {
        let start: usize = digits
            .iter()
            .position(|digit: &u8| *digit != b'0')
            .unwrap_or(digits.len());
        let end: usize = digits
            .iter()
            .rposition(|digit: &u8| *digit != b'0')
            .map_or(start, |last: usize| last + 1);
        Self {
            negative,
            digits: digits[start..end].to_vec(),
            exp: exp + (digits.len() - end) as i64,
        }
    }

    /// Parses the `text` of a number. (ex: `-1.25e-3`)
    ///
    /// # Note
    /// - The text is an optional `-`, digits, an optional `.` and digits, and an optional exponent.
    /// - The exponent is an `e` or an `E`, an optional sign, and digits.
    /// - Leading and trailing zeros are trimmed on the input slices before any allocation.
    /// - Significant digits past [Self::MAX_DIGITS] are collapsed into a trailing sticky `'1'`.
    pub(crate) fn parse(text: &str) -> Option<Self> {
        let bytes: &[u8] = text.as_bytes();
        let negative: bool = bytes.first() == Some(&b'-');
        let rest: &[u8] = &bytes[usize::from(negative)..];
        let (integer, rest): (&[u8], &[u8]) = Self::split_digits(rest);
        if integer.is_empty() {
            return None;
        }
        let (fraction, rest): (&[u8], &[u8]) = match rest.split_first() {
            Some((b'.', after)) => {
                let (fraction, rest): (&[u8], &[u8]) = Self::split_digits(after);
                if fraction.is_empty() {
                    return None;
                }
                (fraction, rest)
            }
            _ => (&[], rest),
        };
        let raw_exp: i128 = Self::parse_exp(rest)?;

        let int_start: usize = integer
            .iter()
            .position(|digit: &u8| *digit != b'0')
            .unwrap_or(integer.len());
        let frac_end: usize = fraction
            .iter()
            .rposition(|digit: &u8| *digit != b'0')
            .map_or(0, |last: usize| last + 1);

        let (head, tail, shift): (&[u8], &[u8], i128) = if int_start < integer.len() {
            if frac_end > 0 {
                (
                    &integer[int_start..],
                    &fraction[..frac_end],
                    -(frac_end as i128),
                )
            } else {
                let int_end: usize = integer
                    .iter()
                    .rposition(|digit: &u8| *digit != b'0')
                    .map_or(int_start, |last: usize| last + 1);
                (
                    &integer[int_start..int_end],
                    &[],
                    (integer.len() - int_end) as i128,
                )
            }
        } else if frac_end > 0 {
            let frac_start: usize = fraction[..frac_end]
                .iter()
                .position(|digit: &u8| *digit != b'0')
                .unwrap_or(frac_end);
            (&fraction[frac_start..frac_end], &[], -(frac_end as i128))
        } else {
            return Some(Self {
                negative,
                digits: Vec::new(),
                exp: 0,
            });
        };

        let total_len: usize = head.len() + tail.len();
        let (digits, extra_exp): (Vec<u8>, i128) = if total_len <= Self::MAX_DIGITS {
            let mut digits: Vec<u8> = Vec::with_capacity(total_len);
            digits.extend_from_slice(head);
            digits.extend_from_slice(tail);
            (digits, 0)
        } else {
            let mut digits: Vec<u8> = Vec::with_capacity(Self::MAX_DIGITS + 1);
            let take_head: usize = head.len().min(Self::MAX_DIGITS);
            digits.extend_from_slice(&head[..take_head]);
            let take_tail: usize = Self::MAX_DIGITS - take_head;
            digits.extend_from_slice(&tail[..take_tail]);
            digits.push(b'1');
            (digits, (total_len - (Self::MAX_DIGITS + 1)) as i128)
        };
        let net_exp: i128 = raw_exp + shift + extra_exp;
        let exp: i64 = net_exp.clamp(-i128::from(Self::MAX_EXP), i128::from(Self::MAX_EXP)) as i64;
        Some(Self {
            negative,
            digits,
            exp,
        })
    }

    /// Splits the leading ASCII digits from the `bytes`.
    fn split_digits(bytes: &[u8]) -> (&[u8], &[u8]) {
        let len: usize = bytes
            .iter()
            .position(|byte: &u8| !byte.is_ascii_digit())
            .unwrap_or(bytes.len());
        bytes.split_at(len)
    }

    /// Parses the exponent in the `bytes`, which are empty when there is none.
    ///
    /// # Note
    /// - An exponent past [Self::MAX_RAW_EXP] is clamped to it before net adjustment.
    fn parse_exp(bytes: &[u8]) -> Option<i128> {
        let Some((first, rest)) = bytes.split_first() else {
            return Some(0);
        };
        if *first != b'e' && *first != b'E' {
            return None;
        }
        let (negative, rest): (bool, &[u8]) = match rest.split_first() {
            Some((b'-', rest)) => (true, rest),
            Some((b'+', rest)) => (false, rest),
            _ => (false, rest),
        };
        let (digits, rest): (&[u8], &[u8]) = Self::split_digits(rest);
        if digits.is_empty() || !rest.is_empty() {
            return None;
        }
        let exp: i128 = digits.iter().fold(0, |exp: i128, digit: &u8| {
            (exp * 10 + i128::from(digit - b'0')).min(Self::MAX_RAW_EXP)
        });
        Some(if negative { -exp } else { exp })
    }
}

impl Decimal {
    //! Properties

    /// Checks if the number is negative.
    #[must_use]
    pub(crate) const fn is_negative(&self) -> bool {
        self.negative
    }

    /// Checks if the number is 0.
    #[must_use]
    pub(crate) fn is_zero(&self) -> bool {
        self.digits.is_empty()
    }

    /// Gets the exponent of `10` that the digits are multiplied by.
    #[must_use]
    pub(crate) const fn exp(&self) -> i64 {
        self.exp
    }

    /// Gets the exponent of the first digit in scientific notation. (ex: 2 for `123`)
    #[must_use]
    pub(crate) fn sci_exp(&self) -> i64 {
        self.exp + self.digits.len() as i64 - 1
    }

    /// Gets the digits as an integer.
    pub(crate) fn to_big_uint(&self) -> BigUint {
        BigUint::from_digits(self.digits.as_slice())
    }
}

impl Decimal {
    //! Text

    /// The exponents in scientific notation of the numbers written without an exponent.
    const FIXED_SCI_EXPS: core::ops::RangeInclusive<i64> = -5..=15;

    /// Gets the text of the number, laid out like the text of an `f64` in JSON.
    ///
    /// # Note
    /// - A number with its first digit from `1e-5` to `1e15` has no exponent. (ex: `0.00125`)
    /// - A whole number of those ends with `.0`, and so does 0. (ex: `1200.0`)
    /// - Any other number has one digit before the point and an exponent. (ex: `1.5e+16`)
    #[must_use]
    pub(crate) fn to_text(&self) -> String {
        let sign: &str = if self.negative { "-" } else { "" };
        if self.is_zero() {
            return format!("{sign}0.0");
        }
        let digits: &str = core::str::from_utf8(self.digits.as_slice()).unwrap_or_default();
        let sci_exp: i64 = self.sci_exp();
        let len: i64 = digits.len() as i64;
        if Self::FIXED_SCI_EXPS.contains(&sci_exp) {
            if self.exp >= 0 {
                let zeros: String = "0".repeat(self.exp as usize);
                format!("{sign}{digits}{zeros}.0")
            } else if sci_exp >= 0 {
                let (integer, fraction): (&str, &str) = digits.split_at(sci_exp as usize + 1);
                format!("{sign}{integer}.{fraction}")
            } else {
                let zeros: String = "0".repeat((-sci_exp - 1) as usize);
                format!("{sign}0.{zeros}{digits}")
            }
        } else {
            let (first, rest): (&str, &str) = digits.split_at(1);
            let point: &str = if len > 1 { "." } else { "" };
            let exp_sign: char = if sci_exp >= 0 { '+' } else { '-' };
            let exp: u64 = sci_exp.unsigned_abs();
            format!("{sign}{first}{point}{rest}e{exp_sign}{exp}")
        }
    }
}
