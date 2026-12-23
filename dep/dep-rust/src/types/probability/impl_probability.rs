/// Implements a probability type that holds the unsigned integer `$bits` in a `bits` field.
///
/// # Note
/// - The probability is `bits / MAX`, where `MAX` is the largest `$bits`.
macro_rules! impl_probability {
    ($name:ident, $bits:ty) => {
        impl $name {
            //! Constants

            /// The probability 0.
            pub const ZERO: Self = Self { bits: 0 };

            /// The probability 1.
            pub const ONE: Self = Self { bits: <$bits>::MAX };
        }

        impl $name {
            //! Construction

            /// Creates the probability of the `bits`, which is `bits / MAX`.
            pub const fn from_bits(bits: $bits) -> Self {
                Self { bits }
            }

            /// Creates the probability nearest to the `value`.
            ///
            /// # Note
            /// - The `value` is clamped to 0 and 1, and NaN is 0.
            /// - A tie rounds away from 0.
            pub fn from_f64(value: f64) -> Self {
                let value: f64 = if value.is_nan() {
                    0.0
                } else {
                    value.clamp(0.0, 1.0)
                };
                let scaled: f64 = value * <$bits>::MAX as f64;
                let floor: $bits = scaled as $bits;
                let bits: $bits = if scaled - (floor as f64) >= 0.5 {
                    floor + 1
                } else {
                    floor
                };
                Self { bits }
            }
        }

        impl $name {
            //! Properties

            /// Gets the bits, which are `probability * MAX`.
            #[must_use]
            pub const fn to_bits(self) -> $bits {
                self.bits
            }

            /// Gets the probability as an `f64`, nearest to `bits / MAX`.
            ///
            /// # Note
            /// - The `f64` is read back as the same probability by [Self::from_f64].
            #[must_use]
            pub fn to_f64(self) -> f64 {
                self.bits as f64 / <$bits>::MAX as f64
            }
        }

        impl core::fmt::Debug for $name {
            fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
                core::fmt::Debug::fmt(&self.to_f64(), f)
            }
        }

        impl core::fmt::Display for $name {
            fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
                core::fmt::Display::fmt(&self.to_f64(), f)
            }
        }
    };
}

pub(crate) use impl_probability;
