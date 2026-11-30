use crate::io::Element;
use crate::io::EncodedEndList;
use crate::types::{
    Date, Duration, Enum, Float32, Float64, Microtime, Millitime, Nanotime, RawFloat32, RawFloat64,
    Uuid,
};
use std::num::NonZeroU16;

/// Defines the little-endian read of an integer type.
macro_rules! read {
    ($read:ident, $type:ty) => {
        #[doc = concat!("Reads the little-endian `", stringify!($type), "` at the `offset`.")]
        ///
        /// # Safety
        /// The value must be within the `bytes`.
        #[inline]
        #[must_use]
        pub unsafe fn $read(bytes: &[u8], offset: usize) -> $type {
            <$type>::from_le_bytes(unsafe { decode_fixed_bytes_unchecked(bytes, offset) })
        }
    };
}

read!(decode_u8_unchecked, u8);
read!(decode_u16_unchecked, u16);
read!(decode_u32_unchecked, u32);
read!(decode_u64_unchecked, u64);
read!(decode_u128_unchecked, u128);
read!(decode_i8_unchecked, i8);
read!(decode_i16_unchecked, i16);
read!(decode_i32_unchecked, i32);
read!(decode_i64_unchecked, i64);
read!(decode_i128_unchecked, i128);

/// Reads the `f32` at the `offset`, which is stored as its little-endian bits.
///
/// # Safety
/// The value must be within the `bytes`, & it must not be `-0.0` or a NaN with the wrong bits.
#[inline]
pub unsafe fn decode_f32_unchecked(bytes: &[u8], offset: usize) -> Float32 {
    unsafe { Float32::from_bits_unchecked(decode_u32_unchecked(bytes, offset)) }
}

/// Reads the `f64` at the `offset`, which is stored as its little-endian bits.
///
/// # Safety
/// The value must be within the `bytes`, & it must not be `-0.0` or a NaN with the wrong bits.
#[inline]
pub unsafe fn decode_f64_unchecked(bytes: &[u8], offset: usize) -> Float64 {
    unsafe { Float64::from_bits_unchecked(decode_u64_unchecked(bytes, offset)) }
}

/// Reads the `f32` that isn't normalized at the `offset`, stored as its little-endian bits.
///
/// # Safety
/// The value must be within the `bytes`.
#[inline]
pub unsafe fn decode_raw_f32_unchecked(bytes: &[u8], offset: usize) -> RawFloat32 {
    RawFloat32::from_bits(unsafe { decode_u32_unchecked(bytes, offset) })
}

/// Reads the `f64` that isn't normalized at the `offset`, stored as its little-endian bits.
///
/// # Safety
/// The value must be within the `bytes`.
#[inline]
pub unsafe fn decode_raw_f64_unchecked(bytes: &[u8], offset: usize) -> RawFloat64 {
    RawFloat64::from_bits(unsafe { decode_u64_unchecked(bytes, offset) })
}

/// Defines the read of a time type, which is stored as its little-endian integer.
macro_rules! read_time {
    ($read:ident, $type:ty, $read_int:ident, $name:literal) => {
        #[doc = concat!("Reads the `", $name, "` at the `offset`, which is stored as its little-endian integer.")]
        ///
        /// # Safety
        /// The value must be within the `bytes`.
        #[inline]
        pub unsafe fn $read(bytes: &[u8], offset: usize) -> $type {
            <$type>::new(unsafe { $read_int(bytes, offset) })
        }
    };
}

read_time!(
    decode_millitime_unchecked,
    Millitime,
    decode_i64_unchecked,
    "millitime"
);
read_time!(
    decode_microtime_unchecked,
    Microtime,
    decode_i64_unchecked,
    "microtime"
);
read_time!(
    decode_nanotime_unchecked,
    Nanotime,
    decode_i64_unchecked,
    "nanotime"
);
read_time!(decode_date_unchecked, Date, decode_i32_unchecked, "date");
read_time!(
    decode_duration_unchecked,
    Duration,
    decode_i64_unchecked,
    "duration"
);

/// Reads the `char` at the `offset`, which is stored as a little-endian `u32`.
///
/// # Safety
/// The value must be within the `bytes`, & it must be a Unicode scalar value.
#[inline]
#[must_use]
pub unsafe fn decode_char_unchecked(bytes: &[u8], offset: usize) -> char {
    unsafe { char::from_u32_unchecked(decode_u32_unchecked(bytes, offset)) }
}

/// Reads the `uuid` at the `offset`, which is stored in the order of its string form.
///
/// # Safety
/// The value must be within the `bytes`.
#[inline]
#[must_use]
pub unsafe fn decode_uuid_unchecked(bytes: &[u8], offset: usize) -> Uuid {
    Uuid::from_bytes(unsafe { decode_fixed_bytes_unchecked(bytes, offset) })
}

/// Reads the `N` bytes at the `offset`.
///
/// # Safety
/// The bytes must be within the `bytes`.
#[inline]
#[must_use]
pub unsafe fn decode_fixed_bytes_unchecked<const N: usize>(bytes: &[u8], offset: usize) -> [u8; N] {
    unsafe { *bytes.as_ptr().add(offset).cast::<[u8; N]>() }
}

/// Reads the `bit` of the byte at the `offset`. (bit 0 is the least significant)
///
/// # Safety
/// The byte must be within the `bytes`, & the `bit` must be less than 8.
#[inline]
#[must_use]
pub unsafe fn decode_bool_bit_unchecked(bytes: &[u8], offset: usize, bit: u8) -> bool {
    unsafe { *bytes.get_unchecked(offset) & (1 << bit) != 0 }
}

/// Reads the enum at the `offset`, which is stored as the little-endian `u16` of its tag number.
///
/// # Safety
/// The value must be within the `bytes`, & it must not be 0.
#[inline]
#[must_use]
pub unsafe fn decode_enum_unchecked<T>(bytes: &[u8], offset: usize) -> T
where
    T: Enum,
{
    T::from_tag_number(unsafe { NonZeroU16::new_unchecked(decode_u16_unchecked(bytes, offset)) })
}

/// Reads the optional enum at the `offset`, which is absent when its tag number is 0.
///
/// # Safety
/// The value must be within the `bytes`.
#[inline]
#[must_use]
pub unsafe fn decode_optional_enum_unchecked<T>(bytes: &[u8], offset: usize) -> Option<T>
where
    T: Enum,
{
    NonZeroU16::new(unsafe { decode_u16_unchecked(bytes, offset) }).map(T::from_tag_number)
}

/// Reads the `bool` byte at the `offset`.
///
/// # Safety
/// The value must be within the `bytes`.
#[inline]
#[must_use]
pub unsafe fn decode_bool_byte_unchecked(bytes: &[u8], offset: usize) -> bool {
    unsafe { *bytes.get_unchecked(offset) != 0 }
}

/// Decodes the plain elements that are stored back to back in the `bytes`.
///
/// # Note
/// - The bytes of a plain element are its value on a little-endian target, so they are copied.
/// - On any other target the elements are decoded one at a time.
///
/// # Safety
/// The `bytes` must be valid elements, & a whole number of them.
/// The type `T` must be plain:
/// - A value of `T` is as large as its encoding & has no padding.
/// - On a little-endian target the bytes of a value of `T` in memory are its encoding.
#[must_use]
pub unsafe fn decode_plain_elements_unchecked<T>(bytes: &[u8]) -> Vec<T>
where
    T: Element + Copy,
{
    let size: usize = std::mem::size_of::<T>();
    debug_assert!(T::SIZE == Some(size) && size > 0);
    debug_assert!(bytes.len().is_multiple_of(size));

    if cfg!(target_endian = "little") {
        let count: usize = bytes.len() / size;
        let mut elements: Vec<T> = Vec::with_capacity(count);
        unsafe {
            std::ptr::copy_nonoverlapping(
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

/// Reads the entry at the `index` of the tail of a variable-size struct.
///
/// # Note
/// - The `count` of ends of the struct are at the `ends` offset.
///
/// # Safety
/// The tail must be valid, & the `index` must be at most the `count`.
#[inline]
#[must_use]
pub unsafe fn read_tail_unchecked(bytes: &[u8], ends: usize, count: usize, index: usize) -> &[u8] {
    unsafe {
        let tail: &[u8] = bytes.get_unchecked(ends..);
        EncodedEndList::new_unchecked(tail, count + 1).element_unchecked(tail, index)
    }
}

/// Reads the entry at the `index` of the tail of a variable-size struct.
///
/// Returns `None` when the entry is empty.
///
/// # Note
/// - The `count` of ends of the struct are at the `ends` offset.
/// - An optional variant has no presence bit, since a variant is never empty.
/// - The entry of an absent optional variant is empty.
///
/// # Safety
/// The tail must be valid, & the `index` must be at most the `count`.
#[inline]
#[must_use]
pub unsafe fn read_optional_tail_unchecked(
    bytes: &[u8],
    ends: usize,
    count: usize,
    index: usize,
) -> Option<&[u8]> {
    let entry: &[u8] = unsafe { read_tail_unchecked(bytes, ends, count, index) };
    if entry.is_empty() { None } else { Some(entry) }
}

/// Reads the `string` at the `index` of the tail of a variable-size struct.
///
/// # Note
/// - The `count` of ends of the struct are at the `ends` offset.
///
/// # Safety
/// The tail must be valid, & the `index` must be at most the `count`.
/// The entry must be valid UTF-8.
#[inline]
#[must_use]
pub unsafe fn read_string_unchecked(bytes: &[u8], ends: usize, count: usize, index: usize) -> &str {
    unsafe { std::str::from_utf8_unchecked(read_tail_unchecked(bytes, ends, count, index)) }
}
