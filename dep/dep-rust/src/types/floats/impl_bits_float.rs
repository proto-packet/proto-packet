/// Implements a float type that is kept as its bits and has one NaN and one zero.
///
/// # Note
/// - The type holds the `$bits` in a `bits` field.
/// - It is for a float that Rust has no stable type of. (ex: `f16`)
/// - The `$exp_mask` has every bit of the exponent set.
macro_rules! impl_bits_float {
    ($name:ident, $bits:ty, $exp_mask:expr, $nan:expr) => {
        impl $name {
            //! Constants

            /// The bits of the one NaN.
            pub const NAN_BITS: $bits = $nan;

            /// The one NaN.
            pub const NAN: Self = Self { bits: $nan };

            /// Positive infinity.
            pub const INFINITY: Self = Self { bits: $exp_mask };

            /// Negative infinity.
            pub const NEG_INFINITY: Self = Self {
                bits: $exp_mask | Self::SIGN_BIT,
            };

            /// The sign bit.
            const SIGN_BIT: $bits = 1 << (<$bits>::BITS - 1);

            /// The bits of the exponent.
            pub(crate) const EXP_MASK: $bits = $exp_mask;

            /// The bits of the fraction, below the exponent.
            const FRACTION_MASK: $bits = !Self::SIGN_BIT & !Self::EXP_MASK;
        }

        impl $name {
            //! Validation

            /// Checks if the `bits` are a value. `-0.0` and any NaN but the one NaN are not.
            #[must_use]
            pub const fn is_valid_bits(bits: $bits) -> bool {
                if Self::is_nan_bits(bits) {
                    bits == Self::NAN_BITS
                } else {
                    bits != Self::SIGN_BIT
                }
            }

            /// Checks if the `bits` are any NaN.
            const fn is_nan_bits(bits: $bits) -> bool {
                bits & !Self::SIGN_BIT > Self::EXP_MASK
            }
        }

        impl $name {
            //! Construction

            /// Creates a new float with the `bits`.
            ///
            /// Returns `None` when the `bits` are `-0.0` or a NaN that isn't the one NaN.
            #[must_use]
            pub const fn from_bits(bits: $bits) -> Option<Self> {
                if Self::is_valid_bits(bits) {
                    Some(Self { bits })
                } else {
                    None
                }
            }

            /// Creates a new float with the `bits`, without checking them.
            ///
            /// # Safety
            /// The `bits` must not be `-0.0` or a NaN that isn't the one NaN.
            pub const unsafe fn from_bits_unchecked(bits: $bits) -> Self {
                debug_assert!(Self::is_valid_bits(bits));

                Self { bits }
            }

            /// Creates a new float with the `bits`, as the one NaN if they are any NaN.
            ///
            /// # Note
            /// - `-0.0` becomes `0.0`.
            pub const fn from_bits_normalized(bits: $bits) -> Self {
                if Self::is_nan_bits(bits) {
                    Self::NAN
                } else if bits == Self::SIGN_BIT {
                    Self { bits: 0 }
                } else {
                    Self { bits }
                }
            }
        }

        impl Ord for $name {
            fn cmp(&self, other: &Self) -> core::cmp::Ordering {
                self.order_key().cmp(&other.order_key())
            }
        }

        impl PartialOrd for $name {
            fn partial_cmp(&self, other: &Self) -> Option<core::cmp::Ordering> {
                Some(self.cmp(other))
            }
        }

        impl $name {
            //! Properties

            /// Gets the bits.
            #[must_use]
            pub const fn to_bits(self) -> $bits {
                self.bits
            }

            /// Checks if the float is the NaN.
            #[must_use]
            pub const fn is_nan(self) -> bool {
                self.bits == Self::NAN_BITS
            }

            /// Checks if the float is neither infinite nor the NaN.
            #[must_use]
            pub const fn is_finite(self) -> bool {
                self.bits & Self::EXP_MASK != Self::EXP_MASK
            }

            /// Checks if the float is less than 0.
            #[must_use]
            pub const fn is_sign_negative(self) -> bool {
                self.bits & Self::SIGN_BIT != 0
            }

            /// Gets the key whose order is the order of the float.
            ///
            /// # Note
            /// - The float is ordered by number, with the NaN last, like `total_cmp`.
            /// - The bits of a negative float are flipped, and a positive float gets its sign bit.
            const fn order_key(self) -> $bits {
                if self.is_sign_negative() {
                    !self.bits
                } else {
                    self.bits | Self::SIGN_BIT
                }
            }
        }
    };
}

pub(crate) use impl_bits_float;
