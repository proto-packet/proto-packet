/// Implements a fixed-point decimal type that holds the scaled `$int` in a `scaled` field.
///
/// # Note
/// - The type has the const generics `P` and `S`, its precision and its scale.
/// - Its precision is from `$min_precision` to `$max_precision`.
macro_rules! impl_fixed {
    ($name:ident, $int:ty, $min_precision:literal, $max_precision:literal) => {
        impl<const P: u32, const S: u32> $name<P, S> {
            //! Constants

            /// The largest scaled integer, which is `P` nines.
            ///
            /// # Note
            /// - It checks `P` and `S` when the code is compiled, and every constructor uses it.
            pub const MAX_SCALED: $int = {
                assert!(
                    P >= $min_precision && P <= $max_precision,
                    "the precision `P` is out of range"
                );
                assert!(S <= P, "the scale `S` is more than the precision `P`");
                <$int>::pow(10, P) - 1
            };

            /// The value 0.
            pub const ZERO: Self = {
                let _ = Self::MAX_SCALED;
                Self { scaled: 0 }
            };
        }

        impl<const P: u32, const S: u32> $name<P, S> {
            //! Validation

            /// Checks if the `scaled` integer has at most `P` digits.
            #[must_use]
            pub const fn is_valid_scaled(scaled: $int) -> bool {
                scaled >= -Self::MAX_SCALED && scaled <= Self::MAX_SCALED
            }
        }

        impl<const P: u32, const S: u32> $name<P, S> {
            //! Construction

            /// Creates the decimal `scaled / 10^S`.
            ///
            /// Returns `None` when the `scaled` integer has more than `P` digits.
            #[must_use]
            pub const fn from_scaled(scaled: $int) -> Option<Self> {
                if Self::is_valid_scaled(scaled) {
                    Some(Self { scaled })
                } else {
                    None
                }
            }

            /// Creates the decimal `scaled / 10^S`, without checking the `scaled` integer.
            ///
            /// # Safety
            /// The `scaled` integer must have at most `P` digits.
            pub const unsafe fn from_scaled_unchecked(scaled: $int) -> Self {
                let _ = Self::MAX_SCALED;
                debug_assert!(Self::is_valid_scaled(scaled));

                Self { scaled }
            }
        }

        impl<const P: u32, const S: u32> Default for $name<P, S> {
            fn default() -> Self {
                Self::ZERO
            }
        }

        impl<const P: u32, const S: u32> $name<P, S> {
            //! Properties

            /// Gets the scaled integer, which is the decimal times `10^S`.
            #[must_use]
            pub const fn scaled(self) -> $int {
                self.scaled
            }

            /// Gets the `f64` nearest to the decimal.
            #[must_use]
            pub fn to_f64(self) -> f64 {
                ::alloc::string::ToString::to_string(&self)
                    .parse::<f64>()
                    .unwrap_or_default()
            }
        }

        impl<const P: u32, const S: u32> $name<P, S> {
            //! Text

            /// Parses the decimal `text`, which has no more digits after the point than `S`.
            ///
            /// # Note
            /// - The text is an optional `-`, digits, and then an optional `.` and digits.
            /// - Nothing is rounded, so text with more digits after the point is rejected.
            #[must_use]
            pub fn from_text(text: &str) -> Option<Self> {
                let (negative, integer, fraction): (bool, &str, &str) =
                    $crate::types::fixed::parse_fixed_text(text, S as usize)?;
                let mut scaled: $int = 0;
                for digit in integer.bytes().chain(fraction.bytes()) {
                    scaled = scaled
                        .checked_mul(10)?
                        .checked_add(<$int>::from(digit - b'0'))?;
                }
                for _ in fraction.len()..S as usize {
                    scaled = scaled.checked_mul(10)?;
                }
                Self::from_scaled(if negative { -scaled } else { scaled })
            }
        }

        impl<const P: u32, const S: u32> core::str::FromStr for $name<P, S> {
            type Err = $crate::Error;

            fn from_str(text: &str) -> Result<Self, Self::Err> {
                Self::from_text(text).ok_or($crate::Error::InvalidFixed)
            }
        }

        impl<const P: u32, const S: u32> core::fmt::Debug for $name<P, S> {
            fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
                core::fmt::Display::fmt(self, f)
            }
        }

        impl<const P: u32, const S: u32> core::fmt::Display for $name<P, S> {
            fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
                let magnitude: u128 = u128::from(self.scaled.unsigned_abs());
                let text: ::alloc::string::String =
                    $crate::types::fixed::fixed_text(self.scaled < 0, magnitude, S);
                f.write_str(text.as_str())
            }
        }
    };
}

pub(crate) use impl_fixed;
