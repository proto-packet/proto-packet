use crate::types::floats::impl_bits_float::impl_bits_float;

/// A 128-bit floating point number, kept as its IEEE 754 bits.
///
/// # Note
/// - `-0.0` is normalized to `0.0`.
/// - `NaN` is normalized to [Float128::NAN_BITS].
/// - Implements `Eq` and `Hash` based on bits, and `Ord` by number with the `NaN` last.
/// - Rust's own `f128` isn't stable, so it converts to and from an `f64` and its exact decimal
///   text.
#[must_use]
#[derive(Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(transparent)]
pub struct Float128 {
    bits: u128,
}

impl_bits_float!(
    Float128,
    u128,
    0x7FFF_0000_0000_0000_0000_0000_0000_0000,
    0x7FFF_8000_0000_0000_0000_0000_0000_0000
);

impl Float128 {
    //! Conversion

    /// The number of fraction bits.
    pub(crate) const FRACTION_BITS: u32 = 112;

    /// The exponent bias.
    pub(crate) const BIAS: i32 = 16383;

    /// The exponent of the lowest bit of a subnormal float. (`2^-16494`)
    pub(crate) const MIN_BIT_EXP: i32 = 1 - Self::BIAS - Self::FRACTION_BITS as i32;

    /// Creates the float of the `value`, which is exact.
    ///
    /// # Note
    /// - Any NaN is the NaN, and `-0.0` is `0.0`.
    pub fn from_f64(value: f64) -> Self {
        let bits: u64 = value.to_bits();
        let sign: u128 = u128::from(bits >> 63) << 127;
        let exp: i32 = ((bits >> 52) & 0x7FF) as i32;
        let fraction: u64 = bits & ((1 << 52) - 1);
        let magnitude: u128 = if exp == 0x7FF {
            Self::EXP_MASK | u128::from(fraction)
        } else if exp == 0 {
            if fraction == 0 {
                0
            } else {
                let top: i32 = 63 - fraction.leading_zeros() as i32;
                let exp: u128 = (top - 1074 + Self::BIAS) as u128;
                let fraction: u128 = (u128::from(fraction) << (112 - top)) & Self::FRACTION_MASK;
                (exp << Self::FRACTION_BITS) | fraction
            }
        } else {
            let exp: u128 = (exp - 1023 + Self::BIAS) as u128;
            (exp << Self::FRACTION_BITS) | (u128::from(fraction) << 60)
        };
        Self::from_bits_normalized(sign | magnitude)
    }

    /// Creates the float of the `value`, which is exact.
    ///
    /// # Note
    /// - Any NaN is the NaN, and `-0.0` is `0.0`.
    pub fn from_f32(value: f32) -> Self {
        Self::from_f64(f64::from(value))
    }

    /// Gets the `f64` nearest to the float, with ties to even.
    ///
    /// # Note
    /// - A float past the largest `f64` is infinite.
    #[must_use]
    pub fn to_f64(self) -> f64 {
        let sign: u64 = u64::from(self.is_sign_negative()) << 63;
        let magnitude: u64 = match self.parts() {
            None if self.is_nan() => return f64::NAN,
            None => 0x7FF0_0000_0000_0000,
            Some((significand, bit_exp)) => Self::round_to_f64(significand, bit_exp),
        };
        f64::from_bits(sign | magnitude)
    }

    /// Gets the bits of the `f64` magnitude nearest to `significand * 2^bit_exp`.
    fn round_to_f64(significand: u128, bit_exp: i32) -> u64 {
        if significand == 0 {
            return 0;
        }
        let top: i32 = 127 - significand.leading_zeros() as i32;
        let exp: i32 = top + bit_exp;
        if exp > 1023 {
            return 0x7FF0_0000_0000_0000;
        }
        let low_exp: i32 = (exp - 52).max(-1074);
        let shift: i32 = low_exp - bit_exp;
        if shift <= 0 {
            let fraction: u64 = (significand << -shift) as u64;
            return Self::f64_bits(low_exp, fraction);
        }
        if shift > 128 {
            return 0;
        }
        let quotient: u128 = significand.checked_shr(shift as u32).unwrap_or(0);
        let rest: u128 = significand & (u128::MAX >> (128 - shift));
        let half: u128 = 1 << (shift - 1);
        let is_up: bool = rest > half || (rest == half && quotient & 1 == 1);
        Self::f64_bits(low_exp, quotient as u64 + u64::from(is_up))
    }

    /// Gets the bits of the `f64` of `significand * 2^low_exp`.
    ///
    /// # Note
    /// - The `significand` is less than `2^53`, or is `2^53` from rounding up.
    /// - A normal `significand` has its 53rd bit, which adds 1 to the exponent bits.
    fn f64_bits(low_exp: i32, significand: u64) -> u64 {
        let exp_bits: u64 = if significand >> 52 != 0 {
            ((low_exp + 1074) as u64) << 52
        } else {
            0
        };
        exp_bits + significand
    }

    /// Gets the integer significand and the exponent of its lowest bit, if the float is finite.
    ///
    /// # Note
    /// - The float is `significand * 2^bit_exp`, without its sign.
    #[must_use]
    pub(crate) const fn parts(self) -> Option<(u128, i32)> {
        if !self.is_finite() {
            return None;
        }
        let exp: i32 = ((self.bits & Self::EXP_MASK) >> Self::FRACTION_BITS) as i32;
        let fraction: u128 = self.bits & Self::FRACTION_MASK;
        Some(if exp == 0 {
            (fraction, Self::MIN_BIT_EXP)
        } else {
            (
                fraction | (1 << Self::FRACTION_BITS),
                exp - 1 + Self::MIN_BIT_EXP,
            )
        })
    }
}

impl From<f64> for Float128 {
    fn from(value: f64) -> Self {
        Self::from_f64(value)
    }
}

impl From<f32> for Float128 {
    fn from(value: f32) -> Self {
        Self::from_f32(value)
    }
}

impl core::fmt::Debug for Float128 {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.write_str(self.to_text().as_str())
    }
}

impl core::fmt::Display for Float128 {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.write_str(self.to_text().as_str())
    }
}
