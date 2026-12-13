use crate::types::BigUint;

/// A decimal number, which is its `digits` times `10^exp`.
///
/// # Note
/// - The digits are ASCII, with no leading & no trailing zeros, so 0 has no digits.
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

    /// The most significant digits of a parsed number.
    ///
    /// # Note
    /// - The math of a parsed number is slow for many digits, so text with more is rejected.
    const MAX_DIGITS: usize = 1000;

    /// The largest exponent of a parsed number, which any larger one is clamped to.
    ///
    /// # Note
    /// - No float type has a value near this, so a clamped number is still 0 or infinite.
    const MAX_EXP: i64 = 1_000_000;
}

impl Decimal {
    //! Construction

    /// Creates the decimal of the `digits` times `10^exp`.
    ///
    /// # Note
    /// - The `digits` must be ASCII digits, & zeros at either end are removed.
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
    /// - The text is an optional `-`, digits, an optional `.` & digits, & an optional exponent.
    /// - The exponent is an `e` or an `E`, an optional sign & digits.
    /// - Text with more than [Self::MAX_DIGITS] significant digits is rejected.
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
        let exp: i64 = Self::parse_exp(rest)?;
        let digits: Vec<u8> = [integer, fraction].concat();
        let decimal: Self = Self::new(negative, digits.as_slice(), exp - fraction.len() as i64);
        (decimal.digits.len() <= Self::MAX_DIGITS).then_some(decimal)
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
    /// - An exponent past [Self::MAX_EXP] is clamped to it.
    fn parse_exp(bytes: &[u8]) -> Option<i64> {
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
        let exp: i64 = digits.iter().fold(0, |exp: i64, digit: &u8| {
            (exp * 10 + i64::from(digit - b'0')).min(Self::MAX_EXP)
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
    const FIXED_SCI_EXPS: std::ops::RangeInclusive<i64> = -5..=15;

    /// Gets the text of the number, laid out like the text of an `f64` in JSON.
    ///
    /// # Note
    /// - A number with its first digit from `1e-5` to `1e15` has no exponent. (ex: `0.00125`)
    /// - A whole number of those ends with `.0`, & so does 0. (ex: `1200.0`)
    /// - Any other number has one digit before the point & an exponent. (ex: `1.5e+16`)
    #[must_use]
    pub(crate) fn to_text(&self) -> String {
        let sign: &str = if self.negative { "-" } else { "" };
        if self.is_zero() {
            return format!("{sign}0.0");
        }
        let digits: &str = std::str::from_utf8(self.digits.as_slice()).unwrap_or_default();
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
