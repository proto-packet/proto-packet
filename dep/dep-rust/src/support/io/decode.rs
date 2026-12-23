use crate::io::Element;
use crate::types::{
    Date, Duration, Enum, Float16, Float32, Float64, Float128, Microtime, Millitime, Nanotime,
    Probability8, Probability16, Probability32, TimeOfDay, Uuid,
};
use alloc::vec::Vec;
use core::num::NonZeroU16;

/// Defines the little-endian read of an integer type.
macro_rules! impl_decode {
    ($read:ident, $type:ty) => {
        #[doc = concat!("Reads the little-endian `", stringify!($type), "` at the `offset`.")]
        ///
        /// # Safety
        /// The value must be within the `bytes`.
        #[inline]
        #[must_use]
        pub(crate) unsafe fn $read(bytes: &[u8], offset: usize) -> $type {
            <$type>::from_le_bytes(unsafe { decode_fixed_bytes_unchecked(bytes, offset) })
        }
    };
}

impl_decode!(decode_u8_unchecked, u8);
impl_decode!(decode_u16_unchecked, u16);
impl_decode!(decode_u32_unchecked, u32);
impl_decode!(decode_u64_unchecked, u64);
impl_decode!(decode_u128_unchecked, u128);
impl_decode!(decode_i8_unchecked, i8);
impl_decode!(decode_i16_unchecked, i16);
impl_decode!(decode_i32_unchecked, i32);
impl_decode!(decode_i64_unchecked, i64);
impl_decode!(decode_i128_unchecked, i128);

/// Reads the `f16` at the `offset`, which is stored as its little-endian bits.
///
/// # Safety
/// The value must be within the `bytes`, and it must not be `-0.0` or a NaN with the wrong bits.
#[inline]
pub(crate) unsafe fn decode_f16_unchecked(bytes: &[u8], offset: usize) -> Float16 {
    unsafe { Float16::from_bits_unchecked(decode_u16_unchecked(bytes, offset)) }
}

/// Reads the `f128` at the `offset`, which is stored as its little-endian bits.
///
/// # Safety
/// The value must be within the `bytes`, and it must not be `-0.0` or a NaN with the wrong bits.
#[inline]
pub(crate) unsafe fn decode_f128_unchecked(bytes: &[u8], offset: usize) -> Float128 {
    unsafe { Float128::from_bits_unchecked(decode_u128_unchecked(bytes, offset)) }
}

/// Defines the read of a probability type, which is stored as its little-endian bits.
macro_rules! impl_decode_probability {
    ($read:ident, $type:ty, $read_int:ident) => {
        /// Reads the probability at the `offset`, which is stored as its little-endian bits.
        ///
        /// # Safety
        /// The value must be within the `bytes`.
        #[inline]
        pub(crate) unsafe fn $read(bytes: &[u8], offset: usize) -> $type {
            <$type>::from_bits(unsafe { $read_int(bytes, offset) })
        }
    };
}

impl_decode_probability!(decode_p8_unchecked, Probability8, decode_u8_unchecked);
impl_decode_probability!(decode_p16_unchecked, Probability16, decode_u16_unchecked);
impl_decode_probability!(decode_p32_unchecked, Probability32, decode_u32_unchecked);

/// Reads the `f32` at the `offset`, which is stored as its little-endian bits.
///
/// # Safety
/// The value must be within the `bytes`, and it must not be `-0.0` or a NaN with the wrong bits.
#[inline]
pub(crate) unsafe fn decode_f32_unchecked(bytes: &[u8], offset: usize) -> Float32 {
    unsafe { Float32::from_bits_unchecked(decode_u32_unchecked(bytes, offset)) }
}

/// Reads the `f64` at the `offset`, which is stored as its little-endian bits.
///
/// # Safety
/// The value must be within the `bytes`, and it must not be `-0.0` or a NaN with the wrong bits.
#[inline]
pub(crate) unsafe fn decode_f64_unchecked(bytes: &[u8], offset: usize) -> Float64 {
    unsafe { Float64::from_bits_unchecked(decode_u64_unchecked(bytes, offset)) }
}

/// Defines the read of a time type, which is stored as its little-endian integer.
macro_rules! impl_decode_time {
    ($read:ident, $type:ty, $read_int:ident, $name:literal) => {
        #[doc = concat!("Reads the `", $name, "` at the `offset`, which is stored as its little-endian integer.")]
        ///
        /// # Safety
        /// The value must be within the `bytes`.
        #[inline]
        pub(crate) unsafe fn $read(bytes: &[u8], offset: usize) -> $type {
            <$type>::new(unsafe { $read_int(bytes, offset) })
        }
    };
}

impl_decode_time!(
    decode_nanotime_unchecked,
    Nanotime,
    decode_i64_unchecked,
    "nanotime"
);
impl_decode_time!(
    decode_microtime_unchecked,
    Microtime,
    decode_i64_unchecked,
    "microtime"
);
impl_decode_time!(
    decode_millitime_unchecked,
    Millitime,
    decode_i64_unchecked,
    "millitime"
);
impl_decode_time!(decode_date_unchecked, Date, decode_i32_unchecked, "date");
impl_decode_time!(
    decode_duration_unchecked,
    Duration,
    decode_i64_unchecked,
    "duration"
);

/// Reads the `timeofday` at the `offset`, which is stored as its little-endian `u64`.
///
/// # Safety
/// The value must be within the `bytes`, and it must be less than a day.
#[inline]
pub(crate) unsafe fn decode_time_of_day_unchecked(bytes: &[u8], offset: usize) -> TimeOfDay {
    unsafe { TimeOfDay::new_unchecked(decode_u64_unchecked(bytes, offset)) }
}

/// Reads the `char` at the `offset`, which is stored as a little-endian `u32`.
///
/// # Safety
/// The value must be within the `bytes`, and it must be a Unicode scalar value.
#[inline]
#[must_use]
pub(crate) unsafe fn decode_char_unchecked(bytes: &[u8], offset: usize) -> char {
    unsafe { char::from_u32_unchecked(decode_u32_unchecked(bytes, offset)) }
}

/// Reads the `uuid` at the `offset`, which is stored as its big-endian bytes.
///
/// # Safety
/// The value must be within the `bytes`.
#[inline]
#[must_use]
pub(crate) unsafe fn decode_uuid_unchecked(bytes: &[u8], offset: usize) -> Uuid {
    Uuid::from_bytes(unsafe { decode_fixed_bytes_unchecked(bytes, offset) })
}

/// Reads the `N` bytes at the `offset`.
///
/// # Safety
/// The bytes must be within the `bytes`.
#[inline]
#[must_use]
pub(crate) unsafe fn decode_fixed_bytes_unchecked<const N: usize>(
    bytes: &[u8],
    offset: usize,
) -> [u8; N] {
    debug_assert!(
        offset
            .checked_add(N)
            .is_some_and(|end: usize| end <= bytes.len())
    );

    unsafe { *bytes.as_ptr().add(offset).cast::<[u8; N]>() }
}

/// Reads the `bit` of the byte at the `offset`. (bit 0 is the least significant)
///
/// # Safety
/// The byte must be within the `bytes`, and the `bit` must be less than 8.
#[inline]
#[must_use]
pub unsafe fn decode_bool_bit_unchecked(bytes: &[u8], offset: usize, bit: u8) -> bool {
    debug_assert!(bit < 8);

    unsafe { *bytes.get_unchecked(offset) & (1 << bit) != 0 }
}

/// Reads the enum at the `offset`, which is stored as the little-endian `u16` of its tag number.
///
/// # Safety
/// The value must be within the `bytes`, and it must not be 0.
#[inline]
#[must_use]
pub unsafe fn decode_enum_unchecked<T>(bytes: &[u8], offset: usize) -> T
where
    T: Enum,
{
    T::from_tag_number(unsafe { NonZeroU16::new_unchecked(decode_u16_unchecked(bytes, offset)) })
}

/// Reads the `bool` byte at the `offset`.
///
/// # Safety
/// The value must be within the `bytes`.
#[inline]
#[must_use]
pub(crate) unsafe fn decode_bool_byte_unchecked(bytes: &[u8], offset: usize) -> bool {
    unsafe { *bytes.get_unchecked(offset) != 0 }
}

/// Decodes the plain elements that are stored back to back in the `bytes`.
///
/// # Note
/// - The bytes of a plain element are its value on a little-endian target, so they are copied.
/// - On any other target the elements are decoded one at a time.
///
/// # Safety
/// The `bytes` must be valid elements, and a whole number of them.
/// The type `T` must be plain:
/// - A value of `T` is as large as its encoding and has no padding.
/// - On a little-endian target the bytes of a value of `T` in memory are its encoding.
#[must_use]
pub unsafe fn decode_plain_elements_unchecked<T>(bytes: &[u8]) -> Vec<T>
where
    T: Element + Copy,
{
    let size: usize = core::mem::size_of::<T>();
    debug_assert!(T::SIZE == Some(size) && size > 0);
    debug_assert!(bytes.len().is_multiple_of(size));

    if cfg!(target_endian = "little") {
        let count: usize = bytes.len() / size;
        let mut elements: Vec<T> = Vec::with_capacity(count);
        unsafe {
            core::ptr::copy_nonoverlapping(
                bytes.as_ptr(),
                elements.as_mut_ptr().cast::<u8>(),
                count * size,
            );
            elements.set_len(count);
        }
        elements
    } else {
        bytes
            .chunks_exact(size)
            .map(|element: &[u8]| T::decode_element(unsafe { T::read_element_unchecked(element) }))
            .collect()
    }
}
