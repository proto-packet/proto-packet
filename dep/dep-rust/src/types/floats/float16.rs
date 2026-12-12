use crate::types::floats::impl_bits_float::impl_bits_float;

/// A 16-bit floating point number, kept as its IEEE 754 bits.
///
/// # Note
/// - `-0.0` is normalized to `0.0`.
/// - `NaN` is normalized to [Float16::NAN_BITS].
/// - Implements `Eq` & `Hash` based on bits, & `Ord` by number with the `NaN` last.
/// - Rust's own `f16` isn't stable, so the math is done as an `f32` or an `f64`.
#[must_use]
#[derive(Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(transparent)]
pub struct Float16 {
    bits: u16,
}

impl_bits_float!(Float16, u16, 0x7C00, 0x7E00);

impl Float16 {
    //! Conversion

    /// The number of fraction bits.
    const FRACTION_BITS: u32 = 10;

    /// The exponent bias.
    const BIAS: i32 = 15;

    /// Creates the float nearest to the `value`, with ties to even.
    ///
    /// # Note
    /// - A value past the largest float is infinite, & any NaN is the NaN.
    pub fn from_f64(value: f64) -> Self {
        if value.is_nan() {
            return Self::NAN;
        }
        let bits: u64 = value.to_bits();
        let sign: u16 = ((bits >> 63) as u16) << 15;
        let exp: i32 = ((bits >> 52) & 0x7FF) as i32;
        if exp == 0x7FF {
            return Self::from_bits_normalized(sign | Self::EXP_MASK);
        }
        if exp == 0 {
            return Self::from_bits_normalized(0);
        }
        let exp: i32 = exp - 1023;
        let significand: u64 = (bits & ((1 << 52) - 1)) | (1 << 52);
        Self::from_bits_normalized(sign | Self::round_magnitude(exp, significand))
    }

    /// Gets the bits of the magnitude of `significand * 2^(exp - 52)`, rounded with ties to even.
    ///
    /// # Note
    /// - The `significand` has its 53rd bit set.
    /// - A subnormal float is a multiple of `2^-24`, & a normal one of `2^(exp - 10)`.
    fn round_magnitude(exp: i32, significand: u64) -> u16 {
        if exp > Self::BIAS {
            return Self::EXP_MASK;
        }
        let min_exp: i32 = 1 - Self::BIAS;
        let shift: i32 = if exp >= min_exp { 42 } else { 28 - exp };
        if shift > 53 {
            return 0;
        }
        let quotient: u64 = significand >> shift;
        let rest: u64 = significand & ((1 << shift) - 1);
        let half: u64 = 1 << (shift - 1);
        let is_up: bool = rest > half || (rest == half && quotient & 1 == 1);
        let exp_bits: u64 = if exp >= min_exp {
            ((exp - min_exp) as u64) << Self::FRACTION_BITS
        } else {
            0
        };
        (exp_bits + quotient + u64::from(is_up)) as u16
    }

    /// Creates the float nearest to the `value`, with ties to even.
    ///
    /// # Note
    /// - A value past the largest float is infinite, & any NaN is the NaN.
    pub fn from_f32(value: f32) -> Self {
        Self::from_f64(f64::from(value))
    }

    /// Gets the value as an `f64`, which is exact.
    #[must_use]
    pub fn to_f64(self) -> f64 {
        let exp: i32 = i32::from((self.bits & Self::EXP_MASK) >> Self::FRACTION_BITS);
        let fraction: u64 = u64::from(self.bits & Self::FRACTION_MASK);
        let magnitude: f64 = if exp == 0x1F {
            if fraction == 0 {
                f64::INFINITY
            } else {
                f64::NAN
            }
        } else if exp == 0 {
            fraction as f64 * f64::from_bits((1023 - 24) << 52)
        } else {
            let exp: u64 = (exp - Self::BIAS + 1023) as u64;
            f64::from_bits((exp << 52) | (fraction << (52 - Self::FRACTION_BITS)))
        };
        if self.is_sign_negative() {
            -magnitude
        } else {
            magnitude
        }
    }

    /// Gets the value as an `f32`, which is exact.
    #[must_use]
    pub fn to_f32(self) -> f32 {
        self.to_f64() as f32
    }

    /// Gets the shortest `f64` that rounds back to the float. (ex: `0.1`)
    ///
    /// # Note
    /// - It is the value of the shortest decimal text of the float, as an `f64`.
    #[must_use]
    pub fn to_shortest_f64(self) -> f64 {
        let value: f64 = self.to_f64();
        if !value.is_finite() || value == 0.0 {
            return value;
        }
        for precision in 0..5 {
            let text: String = format!("{value:.precision$e}");
            if let Ok(shortest) = text.parse::<f64>()
                && Self::from_f64(shortest) == self
            {
                return shortest;
            }
        }
        value
    }
}

impl From<Float16> for f32 {
    fn from(value: Float16) -> Self {
        value.to_f32()
    }
}

impl From<Float16> for f64 {
    fn from(value: Float16) -> Self {
        value.to_f64()
    }
}

impl std::fmt::Debug for Float16 {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        std::fmt::Debug::fmt(&self.to_shortest_f64(), f)
    }
}

impl std::fmt::Display for Float16 {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        std::fmt::Display::fmt(&self.to_shortest_f64(), f)
    }
}
