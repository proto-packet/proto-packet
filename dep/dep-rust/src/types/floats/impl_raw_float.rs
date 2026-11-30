/// Implements a float type that keeps its bits.
///
/// The type holds the `$float` in a `value` field.
macro_rules! impl_raw_float {
    ($name:ident, $float:ty, $bits:ty) => {
        impl $name {
            //! Construction

            /// Creates a new float with the `value`, which keeps its bits.
            pub const fn new(value: $float) -> Self {
                Self { value }
            }

            /// Creates a new float with the `bits`.
            pub const fn from_bits(bits: $bits) -> Self {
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
            fn cmp(&self, other: &Self) -> std::cmp::Ordering {
                self.value.total_cmp(&other.value)
            }
        }

        impl PartialOrd for $name {
            fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
                Some(self.cmp(other))
            }
        }

        impl Eq for $name {}

        impl PartialEq for $name {
            fn eq(&self, other: &Self) -> bool {
                self.to_bits() == other.to_bits()
            }
        }

        impl std::hash::Hash for $name {
            fn hash<H>(&self, state: &mut H)
            where
                H: std::hash::Hasher,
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

        impl std::fmt::Debug for $name {
            fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                std::fmt::Debug::fmt(&self.value, f)
            }
        }

        impl std::fmt::Display for $name {
            fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                std::fmt::Display::fmt(&self.value, f)
            }
        }
    };
}

pub(crate) use impl_raw_float;
