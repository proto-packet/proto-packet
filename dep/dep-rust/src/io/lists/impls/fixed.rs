use crate::Error;
use crate::io::{Element, Source};
use crate::support::{
    check_exact_len, decode_i64_unchecked, decode_i128_unchecked, decode_plain_elements_unchecked,
    encode_i64_unchecked, encode_i128_unchecked, encode_plain_elements_unchecked,
};
use crate::types::{Fixed64, Fixed128};
use alloc::vec::Vec;
use core::cmp::Ordering;

/// Implements the source and the element of a fixed-point decimal type.
///
/// # Note
/// - The decimal is its scaled integer, which has at most `P` digits.
/// - It is plain, so back-to-back values are decoded by a copy once they are checked.
macro_rules! impl_fixed_element {
    ($type:ident, $int:ty, $size:literal, $read:ident, $write:ident) => {
        impl<const P: u32, const S: u32> $type<P, S> {
            //! Validation

            /// Checks the `bytes` of a value.
            ///
            /// # Errors
            /// Returns an error if the scaled integer has more than `P` digits.
            fn check_bytes(bytes: &[u8]) -> Result<(), Error> {
                if Self::is_valid_scaled(unsafe { $read(bytes, 0) }) {
                    Ok(())
                } else {
                    Err(Error::InvalidFixed)
                }
            }
        }

        unsafe impl<const P: u32, const S: u32> Source for $type<P, S> {
            type Native = Self;

            #[inline]
            fn source_len(&self) -> Result<usize, Error> {
                Ok($size)
            }

            #[inline]
            unsafe fn encode_source_unchecked(&self, target: &mut [u8]) -> usize {
                unsafe { $write(self.scaled(), target, 0) };
                $size
            }

            #[inline]
            unsafe fn encode_sources_unchecked(sources: &[Self], target: &mut [u8]) -> usize {
                unsafe { encode_plain_elements_unchecked(sources, target) }
            }
        }

        unsafe impl<const P: u32, const S: u32> Element for $type<P, S> {
            type Ref<'a> = Self;

            type View<'a> = Self;

            const SIZE: Option<usize> = Some($size);

            const LEVELS: Option<usize> = Some(0);

            #[inline]
            fn validate_element(bytes: &[u8]) -> Result<(), Error> {
                check_exact_len(bytes, $size)?;
                Self::check_bytes(bytes)
            }

            #[inline]
            fn validate_elements(bytes: &[u8]) -> Result<(), Error> {
                let (chunks, rest): (&[[u8; $size]], &[u8]) = bytes.as_chunks::<$size>();
                if !rest.is_empty() {
                    return Err(Error::InvalidList);
                }
                let mut is_valid: bool = true;
                for value in chunks {
                    is_valid &= Self::is_valid_scaled(unsafe { $read(value, 0) });
                }
                if is_valid {
                    Ok(())
                } else {
                    Err(Error::InvalidFixed)
                }
            }

            #[inline]
            unsafe fn read_element_unchecked(bytes: &[u8]) -> Self::Ref<'_> {
                unsafe { Self::from_scaled_unchecked($read(bytes, 0)) }
            }

            #[inline]
            fn decode_element(element: Self::Ref<'_>) -> Self {
                element
            }

            #[inline]
            unsafe fn decode_elements_unchecked(bytes: &[u8]) -> Vec<Self> {
                unsafe { decode_plain_elements_unchecked(bytes) }
            }

            #[inline]
            fn element_view(&self) -> Self::View<'_> {
                *self
            }

            #[inline]
            fn ref_view(element: Self::Ref<'_>) -> Self::View<'_> {
                element
            }

            #[inline]
            fn eq_element(&self, element: Self::Ref<'_>) -> bool {
                *self == element
            }

            #[inline]
            fn cmp_element(&self, element: Self::Ref<'_>) -> Ordering {
                self.cmp(&element)
            }

            #[inline]
            fn cmp_refs(a: Self::Ref<'_>, b: Self::Ref<'_>) -> Ordering {
                a.cmp(&b)
            }
        }
    };
}

impl_fixed_element!(Fixed64, i64, 8, decode_i64_unchecked, encode_i64_unchecked);
impl_fixed_element!(
    Fixed128,
    i128,
    16,
    decode_i128_unchecked,
    encode_i128_unchecked
);
