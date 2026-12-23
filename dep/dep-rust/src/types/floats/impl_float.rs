/// Implements a float type that has one NaN and one zero.
///
/// The type holds the `$float` in a `value` field.
macro_rules! impl_float {
    ($name:ident, $float:ty, $bits:ty, $nan:expr) => {
        impl $name {
            //! Constants

            /// The bits of the one NaN.
            pub const NAN_BITS: $bits = $nan;

            /// The one NaN.
            pub const NAN: Self = Self {
                value: <$float>::from_bits($nan),
            };

            /// The bits of `-0.0`, which is never a value.
            const NEGATIVE_ZERO_BITS: $bits = <$float>::to_bits(-0.0);
        }

        impl $name {
            //! Validation

            /// Checks if the `bits` are a value. `-0.0` and any NaN but the one NaN are not.
            #[must_use]
            pub const fn is_valid_bits(bits: $bits) -> bool {
                if <$float>::from_bits(bits).is_nan() {
                    bits == Self::NAN_BITS
                } else {
                    bits != Self::NEGATIVE_ZERO_BITS
                }
            }
        }

        impl $name {
            //! Construction

            /// Creates a new float with the `value`.
            ///
            /// # Note
            /// - Any NaN becomes the one NaN.
            /// - `-0.0` becomes `0.0`.
            pub const fn new(value: $float) -> Self {
                if value.is_nan() {
                    Self::NAN
                } else if value == 0.0 {
                    Self { value: 0.0 }
                } else {
                    Self { value }
                }
            }

            /// Creates a new float with the `bits`.
            ///
            /// Returns `None` when the `bits` are `-0.0` or a NaN that isn't the one NaN.
            #[must_use]
            pub const fn from_bits(bits: $bits) -> Option<Self> {
                if Self::is_valid_bits(bits) {
                    Some(unsafe { Self::from_bits_unchecked(bits) })
                } else {
                    None
                }
            }

            /// Creates a new float with the `bits`, without checking them.
            ///
            /// # Safety
            /// The `bits` must not be `-0.0` or a NaN that isn't the one NaN.
            pub const unsafe fn from_bits_unchecked(bits: $bits) -> Self {
                Self {
                    value: <$float>::from_bits(bits),
                }
            }
        }

        impl From<$float> for $name {
            fn from(value: $float) -> Self {
                Self::new(value)
            }
        }

        impl From<$name> for $float {
            fn from(value: $name) -> Self {
                value.value
            }
        }

        impl Ord for $name {
            fn cmp(&self, other: &Self) -> core::cmp::Ordering {
                self.value.total_cmp(&other.value)
            }
        }

        impl PartialOrd for $name {
            fn partial_cmp(&self, other: &Self) -> Option<core::cmp::Ordering> {
                Some(self.cmp(other))
            }
        }

        impl Eq for $name {}

        impl PartialEq for $name {
            fn eq(&self, other: &Self) -> bool {
                self.to_bits() == other.to_bits()
            }
        }

        impl core::hash::Hash for $name {
            fn hash<H>(&self, state: &mut H)
            where
                H: core::hash::Hasher,
            {
                self.to_bits().hash(state);
            }
        }

        impl $name {
            //! Properties

            /// Gets the value.
            #[must_use]
            pub const fn value(self) -> $float {
                self.value
            }

            /// Gets the bits.
            #[must_use]
            pub const fn to_bits(self) -> $bits {
                self.value.to_bits()
            }
        }

        impl core::fmt::Debug for $name {
            fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
                core::fmt::Debug::fmt(&self.value, f)
            }
        }

        impl core::fmt::Display for $name {
            fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
                core::fmt::Display::fmt(&self.value, f)
            }
        }
    };
}

pub(crate) use impl_float;
