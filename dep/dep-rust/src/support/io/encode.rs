use crate::types::{
    Date, Duration, Enum, Float16, Float32, Float64, Float128, Microtime, Millitime, Nanotime,
    Probability8, Probability16, Probability32, TimeOfDay, Uuid,
};

/// The length of the longest encoding that is written on the stack, not to a new vec.
pub(crate) const STACK_LEN: usize = 64;

/// Defines the function with the `fn_name` that encodes the `value_type`.
macro_rules! impl_encode {
    ($fn_name:ident, $value_type:ty) => {
        /// Encodes the `value` to the `target` at the `offset`.
        ///
        /// # Safety
        /// The value must be within the `target`.
        #[inline]
        pub(crate) unsafe fn $fn_name(value: $value_type, target: &mut [u8], offset: usize) {
            unsafe {
                $crate::support::encode_fixed_bytes_unchecked(value.to_le_bytes(), target, offset)
            }
        }
    };
}

impl_encode!(encode_u8_unchecked, u8);
impl_encode!(encode_u16_unchecked, u16);
impl_encode!(encode_u32_unchecked, u32);
impl_encode!(encode_u64_unchecked, u64);
impl_encode!(encode_u128_unchecked, u128);
impl_encode!(encode_i8_unchecked, i8);
impl_encode!(encode_i16_unchecked, i16);
impl_encode!(encode_i32_unchecked, i32);
impl_encode!(encode_i64_unchecked, i64);
impl_encode!(encode_i128_unchecked, i128);

/// Encodes the `value` to the `target` at the `offset`, as its little-endian bits.
///
/// # Safety
/// The value must be within the `target`.
#[inline]
pub(crate) unsafe fn encode_f16_unchecked(value: Float16, target: &mut [u8], offset: usize) {
    unsafe { encode_u16_unchecked(value.to_bits(), target, offset) }
}

/// Encodes the `value` to the `target` at the `offset`, as its little-endian bits.
///
/// # Safety
/// The value must be within the `target`.
#[inline]
pub(crate) unsafe fn encode_f128_unchecked(value: Float128, target: &mut [u8], offset: usize) {
    unsafe { encode_u128_unchecked(value.to_bits(), target, offset) }
}

/// Defines the function with the `fn_name` that encodes the probability `value_type`.
///
/// # Note
/// - The probability is encoded as its little-endian bits.
macro_rules! impl_encode_probability {
    ($fn_name:ident, $value_type:ty, $encode_int:ident) => {
        /// Encodes the `value` to the `target` at the `offset`, as its little-endian bits.
        ///
        /// # Safety
        /// The value must be within the `target`.
        #[inline]
        pub(crate) unsafe fn $fn_name(value: $value_type, target: &mut [u8], offset: usize) {
            unsafe { $encode_int(value.to_bits(), target, offset) }
        }
    };
}

impl_encode_probability!(encode_p8_unchecked, Probability8, encode_u8_unchecked);
impl_encode_probability!(encode_p16_unchecked, Probability16, encode_u16_unchecked);
impl_encode_probability!(encode_p32_unchecked, Probability32, encode_u32_unchecked);

/// Encodes the `value` to the `target` at the `offset`, as its little-endian bits.
///
/// # Safety
/// The value must be within the `target`.
#[inline]
pub(crate) unsafe fn encode_f32_unchecked(value: Float32, target: &mut [u8], offset: usize) {
    unsafe { encode_u32_unchecked(value.to_bits(), target, offset) }
}

/// Encodes the `value` to the `target` at the `offset`, as its little-endian bits.
///
/// # Safety
/// The value must be within the `target`.
#[inline]
pub(crate) unsafe fn encode_f64_unchecked(value: Float64, target: &mut [u8], offset: usize) {
    unsafe { encode_u64_unchecked(value.to_bits(), target, offset) }
}

/// Defines the function with the `fn_name` that encodes the time `value_type`.
///
/// # Note
/// - The time is encoded as its little-endian integer.
macro_rules! impl_encode_time {
    ($fn_name:ident, $value_type:ty, $encode_int:ident) => {
        /// Encodes the `value` to the `target` at the `offset`, as its little-endian integer.
        ///
        /// # Safety
        /// The value must be within the `target`.
        #[inline]
        pub(crate) unsafe fn $fn_name(value: $value_type, target: &mut [u8], offset: usize) {
            unsafe { $encode_int(value.value(), target, offset) }
        }
    };
}

impl_encode_time!(encode_nanotime_unchecked, Nanotime, encode_i64_unchecked);
impl_encode_time!(encode_microtime_unchecked, Microtime, encode_i64_unchecked);
impl_encode_time!(encode_millitime_unchecked, Millitime, encode_i64_unchecked);
impl_encode_time!(encode_date_unchecked, Date, encode_i32_unchecked);
impl_encode_time!(encode_duration_unchecked, Duration, encode_i64_unchecked);
impl_encode_time!(
    encode_time_of_day_unchecked,
    TimeOfDay,
    encode_u64_unchecked
);

/// Encodes the `value` to the `target` at the `offset`.
///
/// # Safety
/// The value must be within the `target`.
#[inline]
pub(crate) unsafe fn encode_bool_byte_unchecked(value: bool, target: &mut [u8], offset: usize) {
    unsafe { encode_u8_unchecked(u8::from(value), target, offset) }
}

/// Encodes the `value` to the `target` at the `offset` and `bit`. (bit 0 is least significant)
///
/// # Safety
/// The value must be within the `target`, and the `bit` must be less than 8.
#[inline]
pub unsafe fn encode_bool_bit_unchecked(value: bool, target: &mut [u8], offset: usize, bit: u8) {
    debug_assert!(bit < 8);

    let byte: &mut u8 = unsafe { target.get_unchecked_mut(offset) };
    *byte = (*byte & !(1 << bit)) | (u8::from(value) << bit);
}

/// Encodes the `value` to the `target` at the `offset`.
///
/// # Safety
/// The value must be within the `target`.
#[inline]
pub(crate) unsafe fn encode_char_unchecked(value: char, target: &mut [u8], offset: usize) {
    unsafe { encode_u32_unchecked(u32::from(value), target, offset) }
}

/// Encodes the `value` to the `target` at the `offset`, as its big-endian bytes.
///
/// # Safety
/// The value must be within the `target`.
#[inline]
pub(crate) unsafe fn encode_uuid_unchecked(value: Uuid, target: &mut [u8], offset: usize) {
    unsafe { encode_fixed_bytes_unchecked(value.into_bytes(), target, offset) }
}

/// Encodes the `value` to the `target` at the `offset`.
///
/// # Safety
/// The value must be within the `target`.
#[inline]
pub(crate) unsafe fn encode_fixed_bytes_unchecked<const N: usize>(
    value: [u8; N],
    target: &mut [u8],
    offset: usize,
) {
    debug_assert!(
        offset
            .checked_add(N)
            .is_some_and(|end: usize| end <= target.len())
    );

    unsafe { *target.as_mut_ptr().add(offset).cast::<[u8; N]>() = value }
}

/// Encodes the enum `value` to the `target` at the `offset`, as its tag number.
///
/// # Note
/// - The tag number is stored as a little-endian `u16`.
///
/// # Safety
/// The value must be within the `target`.
#[inline]
pub unsafe fn encode_enum_unchecked<T>(value: T, target: &mut [u8], offset: usize)
where
    T: Enum,
{
    unsafe { encode_u16_unchecked(value.tag_number().get(), target, offset) }
}

/// Encodes the `value` to the `target` at the `offset`. Returns the offset after it.
///
/// # Safety
/// The value must be within the `target`.
#[inline]
pub(crate) unsafe fn encode_string_unchecked(
    value: &str,
    target: &mut [u8],
    offset: usize,
) -> usize {
    debug_assert!(
        offset
            .checked_add(value.len())
            .is_some_and(|end: usize| end <= target.len())
    );

    unsafe { copy_bytes(value.as_ptr(), target.as_mut_ptr().add(offset), value.len()) };
    offset + value.len()
}

/// Encodes the `end` of a tail entry to the `target` at the `offset`, as a little-endian `u32`.
///
/// # Safety
/// The value must be within the `target`, and the `end` must be at most `u32::MAX`.
#[inline]
pub unsafe fn encode_end_unchecked(end: usize, target: &mut [u8], offset: usize) {
    debug_assert!(end <= u32::MAX as usize);

    unsafe { encode_u32_unchecked(end as u32, target, offset) }
}

/// Copies `len` bytes from the `source` to the `target`.
///
/// # Note
/// - A copy of at most 32 bytes is made of overlapping loads and stores, so a length only picks one
///   of 4 ways.
/// - A call of `memcpy` picks its way by the length after the call.
///
/// # Safety
/// The `len` bytes must be within the `source` and the `target`, which must not overlap.
#[inline(always)]
unsafe fn copy_bytes(source: *const u8, target: *mut u8, len: usize) {
    unsafe {
        if len > 32 {
            core::ptr::copy_nonoverlapping(source, target, len);
        } else if len >= 8 {
            let middle: usize = if len < 16 { len - 8 } else { 8 };
            let late: usize = if len < 17 { 0 } else { len - 16 };
            let first: u64 = source.cast::<u64>().read_unaligned();
            let second: u64 = source.add(middle).cast::<u64>().read_unaligned();
            let third: u64 = source.add(late).cast::<u64>().read_unaligned();
            let last: u64 = source.add(len - 8).cast::<u64>().read_unaligned();
            target.cast::<u64>().write_unaligned(first);
            target.add(middle).cast::<u64>().write_unaligned(second);
            target.add(late).cast::<u64>().write_unaligned(third);
            target.add(len - 8).cast::<u64>().write_unaligned(last);
        } else if len >= 4 {
            let first: u32 = source.cast::<u32>().read_unaligned();
            let last: u32 = source.add(len - 4).cast::<u32>().read_unaligned();
            target.cast::<u32>().write_unaligned(first);
            target.add(len - 4).cast::<u32>().write_unaligned(last);
        } else if len > 0 {
            let first: u8 = *source;
            let middle: u8 = *source.add(len / 2);
            let last: u8 = *source.add(len - 1);
            *target = first;
            *target.add(len / 2) = middle;
            *target.add(len - 1) = last;
        }
    }
}
