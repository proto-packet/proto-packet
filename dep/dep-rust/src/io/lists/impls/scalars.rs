use crate::Error;
use crate::io::{Element, Source};
use crate::support::{
    check_bool, check_char, check_exact_len, check_f16, check_f32, check_f64, check_f128,
    check_time_of_day, decode_bool_byte_unchecked, decode_char_unchecked, decode_date_unchecked,
    decode_duration_unchecked, decode_f16_unchecked, decode_f32_unchecked, decode_f64_unchecked,
    decode_f128_unchecked, decode_i8_unchecked, decode_i16_unchecked, decode_i32_unchecked,
    decode_i64_unchecked, decode_i128_unchecked, decode_microtime_unchecked,
    decode_millitime_unchecked, decode_nanotime_unchecked, decode_p8_unchecked,
    decode_p16_unchecked, decode_p32_unchecked, decode_plain_elements_unchecked,
    decode_time_of_day_unchecked, decode_u8_unchecked, decode_u16_unchecked, decode_u32_unchecked,
    decode_u64_unchecked, decode_u128_unchecked, decode_uuid_unchecked, encode_bool_byte_unchecked,
    encode_char_unchecked, encode_date_unchecked, encode_duration_unchecked, encode_f16_unchecked,
    encode_f32_unchecked, encode_f64_unchecked, encode_f128_unchecked, encode_i8_unchecked,
    encode_i16_unchecked, encode_i32_unchecked, encode_i64_unchecked, encode_i128_unchecked,
    encode_microtime_unchecked, encode_millitime_unchecked, encode_nanotime_unchecked,
    encode_p8_unchecked, encode_p16_unchecked, encode_p32_unchecked,
    encode_plain_elements_unchecked, encode_time_of_day_unchecked, encode_u8_unchecked,
    encode_u16_unchecked, encode_u32_unchecked, encode_u64_unchecked, encode_u128_unchecked,
    encode_uuid_unchecked,
};
use crate::types::{
    Date, Duration, Float16, Float32, Float64, Float128, Microtime, Millitime, Nanotime,
    Probability8, Probability16, Probability32, TimeOfDay, Uuid,
};
use alloc::vec::Vec;
use core::cmp::Ordering;

/// Checks nothing, for a type whose every value of the right size is valid.
const fn check_none(_bytes: &[u8], _offset: usize) -> Result<(), Error> {
    Ok(())
}

/// Checks nothing, for back-to-back values of a type whose every value is valid.
const fn check_all_none(_bytes: &[u8]) -> Result<(), Error> {
    Ok(())
}

/// Checks the `bytes` of back-to-back `bool` values, which are each 0 or 1.
///
/// # Note
/// - Every byte is 0 or 1 when all of them together have no other bit.
/// - So there is one test after the loop, instead of one for each byte.
fn check_all_bools(bytes: &[u8]) -> Result<(), Error> {
    let bits: u8 = bytes.iter().fold(0, |bits: u8, byte: &u8| bits | *byte);
    if bits <= 1 {
        Ok(())
    } else {
        Err(Error::InvalidBool)
    }
}

/// Checks the `bytes` of back-to-back `char` values, in one loop with one test after it.
fn check_all_chars(bytes: &[u8]) -> Result<(), Error> {
    let mut is_valid: bool = true;
    for value in bytes.as_chunks::<4>().0 {
        is_valid &= char::from_u32(unsafe { decode_u32_unchecked(value, 0) }).is_some();
    }
    if is_valid {
        Ok(())
    } else {
        Err(Error::InvalidChar)
    }
}

/// Checks the `bytes` of back-to-back `f16` values, in one loop with one test after it.
fn check_all_f16(bytes: &[u8]) -> Result<(), Error> {
    let mut is_valid: bool = true;
    for value in bytes.as_chunks::<2>().0 {
        is_valid &= Float16::is_valid_bits(unsafe { decode_u16_unchecked(value, 0) });
    }
    if is_valid {
        Ok(())
    } else {
        Err(Error::InvalidFloat)
    }
}

/// Checks the `bytes` of back-to-back `f128` values, in one loop with one test after it.
fn check_all_f128(bytes: &[u8]) -> Result<(), Error> {
    let mut is_valid: bool = true;
    for value in bytes.as_chunks::<16>().0 {
        is_valid &= Float128::is_valid_bits(unsafe { decode_u128_unchecked(value, 0) });
    }
    if is_valid {
        Ok(())
    } else {
        Err(Error::InvalidFloat)
    }
}

/// Checks the `bytes` of back-to-back `f32` values, in one loop with one test after it.
fn check_all_f32(bytes: &[u8]) -> Result<(), Error> {
    let mut is_valid: bool = true;
    for value in bytes.as_chunks::<4>().0 {
        is_valid &= Float32::is_valid_bits(unsafe { decode_u32_unchecked(value, 0) });
    }
    if is_valid {
        Ok(())
    } else {
        Err(Error::InvalidFloat)
    }
}

/// Checks the `bytes` of back-to-back `f64` values, in one loop with one test after it.
fn check_all_f64(bytes: &[u8]) -> Result<(), Error> {
    let mut is_valid: bool = true;
    for value in bytes.as_chunks::<8>().0 {
        is_valid &= Float64::is_valid_bits(unsafe { decode_u64_unchecked(value, 0) });
    }
    if is_valid {
        Ok(())
    } else {
        Err(Error::InvalidFloat)
    }
}

/// Checks the `bytes` of back-to-back `timeofday` values, in one loop with one test after it.
fn check_all_times_of_day(bytes: &[u8]) -> Result<(), Error> {
    let mut is_valid: bool = true;
    for value in bytes.as_chunks::<8>().0 {
        is_valid &= unsafe { decode_u64_unchecked(value, 0) } < TimeOfDay::DAY;
    }
    if is_valid {
        Ok(())
    } else {
        Err(Error::InvalidTimeOfDay)
    }
}

/// Implements the source and the element of a fixed-size type that is read and written whole.
///
/// # Note
/// - The `check` validates the value at an offset of the bytes.
/// - The `check_all` validates values that are back to back.
/// - The `is_bit` flag is for a type that is a bit in an array.
/// - Each of these types is plain, so a value in memory is as large as its encoding.
/// - A value of a plain type has the same bytes as its encoding on a little-endian target.
/// - So back-to-back values are decoded by a copy.
macro_rules! impl_value_element {
    ($type:ty, $size:literal, $read:ident, $write:ident, $check:ident, $check_all:ident) => {
        impl_value_element!($type, $size, $read, $write, $check, $check_all, false);
    };
    (
        $type:ty,
        $size:literal,
        $read:ident,
        $write:ident,
        $check:ident,
        $check_all:ident,
        $is_bit:literal
    ) => {
        unsafe impl Source for $type {
            type Native = Self;

            #[inline]
            fn source_len(&self) -> Result<usize, Error> {
                Ok($size)
            }

            #[inline]
            unsafe fn encode_source_unchecked(&self, target: &mut [u8]) -> usize {
                unsafe { $write(*self, target, 0) };
                $size
            }

            #[inline]
            unsafe fn encode_sources_unchecked(sources: &[Self], target: &mut [u8]) -> usize {
                unsafe { encode_plain_elements_unchecked(sources, target) }
            }
        }

        unsafe impl Element for $type {
            type Ref<'a> = $type;

            type View<'a> = $type;

            const SIZE: Option<usize> = Some($size);

            const LEVELS: Option<usize> = Some(0);

            const IS_BIT: bool = $is_bit;

            #[inline]
            fn validate_element(bytes: &[u8]) -> Result<(), Error> {
                check_exact_len(bytes, $size)?;
                $check(bytes, 0)
            }

            #[inline]
            fn validate_elements(bytes: &[u8]) -> Result<(), Error> {
                if $size > 1 && !bytes.len().is_multiple_of($size) {
                    return Err(Error::InvalidList);
                }
                $check_all(bytes)
            }

            #[inline]
            unsafe fn read_element_unchecked(bytes: &[u8]) -> Self::Ref<'_> {
                unsafe { $read(bytes, 0) }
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

impl_value_element!(
    u8,
    1,
    decode_u8_unchecked,
    encode_u8_unchecked,
    check_none,
    check_all_none
);
impl_value_element!(
    u16,
    2,
    decode_u16_unchecked,
    encode_u16_unchecked,
    check_none,
    check_all_none
);
impl_value_element!(
    u32,
    4,
    decode_u32_unchecked,
    encode_u32_unchecked,
    check_none,
    check_all_none
);
impl_value_element!(
    u64,
    8,
    decode_u64_unchecked,
    encode_u64_unchecked,
    check_none,
    check_all_none
);
impl_value_element!(
    u128,
    16,
    decode_u128_unchecked,
    encode_u128_unchecked,
    check_none,
    check_all_none
);
impl_value_element!(
    i8,
    1,
    decode_i8_unchecked,
    encode_i8_unchecked,
    check_none,
    check_all_none
);
impl_value_element!(
    i16,
    2,
    decode_i16_unchecked,
    encode_i16_unchecked,
    check_none,
    check_all_none
);
impl_value_element!(
    i32,
    4,
    decode_i32_unchecked,
    encode_i32_unchecked,
    check_none,
    check_all_none
);
impl_value_element!(
    i64,
    8,
    decode_i64_unchecked,
    encode_i64_unchecked,
    check_none,
    check_all_none
);
impl_value_element!(
    i128,
    16,
    decode_i128_unchecked,
    encode_i128_unchecked,
    check_none,
    check_all_none
);
impl_value_element!(
    bool,
    1,
    decode_bool_byte_unchecked,
    encode_bool_byte_unchecked,
    check_bool,
    check_all_bools,
    true
);
impl_value_element!(
    char,
    4,
    decode_char_unchecked,
    encode_char_unchecked,
    check_char,
    check_all_chars
);
impl_value_element!(
    Float32,
    4,
    decode_f32_unchecked,
    encode_f32_unchecked,
    check_f32,
    check_all_f32
);
impl_value_element!(
    Float64,
    8,
    decode_f64_unchecked,
    encode_f64_unchecked,
    check_f64,
    check_all_f64
);
impl_value_element!(
    Float16,
    2,
    decode_f16_unchecked,
    encode_f16_unchecked,
    check_f16,
    check_all_f16
);
impl_value_element!(
    Float128,
    16,
    decode_f128_unchecked,
    encode_f128_unchecked,
    check_f128,
    check_all_f128
);
impl_value_element!(
    Probability8,
    1,
    decode_p8_unchecked,
    encode_p8_unchecked,
    check_none,
    check_all_none
);
impl_value_element!(
    Probability16,
    2,
    decode_p16_unchecked,
    encode_p16_unchecked,
    check_none,
    check_all_none
);
impl_value_element!(
    Probability32,
    4,
    decode_p32_unchecked,
    encode_p32_unchecked,
    check_none,
    check_all_none
);
impl_value_element!(
    Uuid,
    16,
    decode_uuid_unchecked,
    encode_uuid_unchecked,
    check_none,
    check_all_none
);
impl_value_element!(
    Millitime,
    8,
    decode_millitime_unchecked,
    encode_millitime_unchecked,
    check_none,
    check_all_none
);
impl_value_element!(
    Microtime,
    8,
    decode_microtime_unchecked,
    encode_microtime_unchecked,
    check_none,
    check_all_none
);
impl_value_element!(
    Nanotime,
    8,
    decode_nanotime_unchecked,
    encode_nanotime_unchecked,
    check_none,
    check_all_none
);
impl_value_element!(
    Date,
    4,
    decode_date_unchecked,
    encode_date_unchecked,
    check_none,
    check_all_none
);
impl_value_element!(
    Duration,
    8,
    decode_duration_unchecked,
    encode_duration_unchecked,
    check_none,
    check_all_none
);
impl_value_element!(
    TimeOfDay,
    8,
    decode_time_of_day_unchecked,
    encode_time_of_day_unchecked,
    check_time_of_day,
    check_all_times_of_day
);
