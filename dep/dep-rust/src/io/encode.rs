use crate::DecodeError;
use crate::build::{List, Map, Source};
use crate::io::Element;
use crate::io::{
    EncodedEndList, FIELD_LEVELS, MAX_NESTED_LEVELS, check_struct_len, decode_u32_unchecked,
    is_within_levels,
};
use crate::types::{
    Date, Duration, Enum, Float32, Float64, Microtime, Millitime, Nanotime, RawFloat32, RawFloat64,
    Uuid,
};
use std::borrow::Borrow;
use std::collections::BTreeMap;
use std::ops::Range;

/// Defines the function with the `fn_name` that encodes the `value_type`.
macro_rules! impl_encode {
    ($fn_name:ident, $value_type:ty) => {
        /// Encodes the `value` to the `target` at the `offset`.
        ///
        /// # Safety
        /// The value must be within the `target`.
        #[inline]
        pub unsafe fn $fn_name(value: $value_type, target: &mut [u8], offset: usize) {
            unsafe { $crate::io::encode_fixed_bytes_unchecked(value.to_le_bytes(), target, offset) }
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
pub unsafe fn encode_f32_unchecked(value: Float32, target: &mut [u8], offset: usize) {
    unsafe { encode_u32_unchecked(value.to_bits(), target, offset) }
}

/// Encodes the `value` to the `target` at the `offset`, as its little-endian bits.
///
/// # Safety
/// The value must be within the `target`.
#[inline]
pub unsafe fn encode_f64_unchecked(value: Float64, target: &mut [u8], offset: usize) {
    unsafe { encode_u64_unchecked(value.to_bits(), target, offset) }
}

/// Encodes the `value` that isn't normalized to the `target` at the `offset`.
///
/// # Note
/// - The value is encoded as its little-endian bits.
///
/// # Safety
/// The value must be within the `target`.
#[inline]
pub unsafe fn encode_raw_f32_unchecked(value: RawFloat32, target: &mut [u8], offset: usize) {
    unsafe { encode_u32_unchecked(value.to_bits(), target, offset) }
}

/// Encodes the `value` that isn't normalized to the `target` at the `offset`.
///
/// # Note
/// - The value is encoded as its little-endian bits.
///
/// # Safety
/// The value must be within the `target`.
#[inline]
pub unsafe fn encode_raw_f64_unchecked(value: RawFloat64, target: &mut [u8], offset: usize) {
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
        pub unsafe fn $fn_name(value: $value_type, target: &mut [u8], offset: usize) {
            unsafe { $encode_int(value.value(), target, offset) }
        }
    };
}

impl_encode_time!(encode_nanotime_unchecked, Nanotime, encode_i64_unchecked);
impl_encode_time!(encode_microtime_unchecked, Microtime, encode_i64_unchecked);
impl_encode_time!(encode_millitime_unchecked, Millitime, encode_i64_unchecked);
impl_encode_time!(encode_date_unchecked, Date, encode_i32_unchecked);
impl_encode_time!(encode_duration_unchecked, Duration, encode_i64_unchecked);

/// Encodes the `value` to the `target` at the `offset`.
///
/// # Safety
/// The value must be within the `target`.
#[inline]
pub unsafe fn encode_bool_byte_unchecked(value: bool, target: &mut [u8], offset: usize) {
    unsafe { encode_u8_unchecked(u8::from(value), target, offset) }
}

/// Encodes the `value` to the `target` at the `offset` and `bit`. (bit 0 is least significant)
///
/// # Safety
/// The value must be within the `target`, & the `bit` must be less than 8.
#[inline]
pub unsafe fn encode_bool_bit_unchecked(value: bool, target: &mut [u8], offset: usize, bit: u8) {
    let byte: &mut u8 = unsafe { target.get_unchecked_mut(offset) };
    *byte = (*byte & !(1 << bit)) | (u8::from(value) << bit);
}

/// Encodes the `value` to the `target` at the `offset`.
///
/// # Safety
/// The value must be within the `target`.
#[inline]
pub unsafe fn encode_char_unchecked(value: char, target: &mut [u8], offset: usize) {
    unsafe { encode_u32_unchecked(u32::from(value), target, offset) }
}

/// Encodes the `value` to the `target` at the `offset`, in the order of its string form.
///
/// # Safety
/// The value must be within the `target`.
#[inline]
pub unsafe fn encode_uuid_unchecked(value: Uuid, target: &mut [u8], offset: usize) {
    unsafe { encode_fixed_bytes_unchecked(value.into_bytes(), target, offset) }
}

/// Encodes the `value` to the `target` at the `offset`.
///
/// # Safety
/// The value must be within the `target`.
#[inline]
pub unsafe fn encode_fixed_bytes_unchecked<const N: usize>(
    value: [u8; N],
    target: &mut [u8],
    offset: usize,
) {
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

/// Encodes the optional enum `value` to the `target` at the `offset`, as its tag number.
///
/// # Note
/// - The tag number is stored as a little-endian `u16`.
/// - The tag number of an absent enum is 0.
///
/// # Safety
/// The value must be within the `target`.
#[inline]
pub unsafe fn encode_optional_enum_unchecked<T>(value: Option<T>, target: &mut [u8], offset: usize)
where
    T: Enum,
{
    let tag_number: u16 = value.map_or(0, |value: T| value.tag_number().get());
    unsafe { encode_u16_unchecked(tag_number, target, offset) }
}

/// Encodes the `value` to the `target` at the `offset`. Returns the offset after it.
///
/// # Safety
/// The value must be within the `target`.
#[inline]
pub unsafe fn encode_string_unchecked(value: &str, target: &mut [u8], offset: usize) -> usize {
    unsafe {
        std::ptr::copy_nonoverlapping(value.as_ptr(), target.as_mut_ptr().add(offset), value.len());
    }
    offset + value.len()
}

/// Encodes the `end` of a tail entry to the `target` at the `offset`, as a little-endian `u32`.
///
/// # Safety
/// The value must be within the `target`, & the `end` must be at most `u32::MAX`.
#[inline]
pub unsafe fn encode_end_unchecked(end: usize, target: &mut [u8], offset: usize) {
    debug_assert!(end <= u32::MAX as usize);

    unsafe { encode_u32_unchecked(end as u32, target, offset) }
}

/// Sets the entry at the `index` of the tail of a variable-size struct to the `value`.
///
/// # Note
/// - The `count` of ends of the struct are at the `ends` offset.
/// - A `value` as long as the entry was is written over it.
/// - A `value` of another length changes the length of the `bytes`.
/// - A change of length moves the bytes after the entry once, & changes the ends after it.
/// - A message has the same tail after its tags, so its setters use this too.
///
/// # Errors
/// Returns an error if the struct would be more than `u32::MAX` bytes.
///
/// # Safety
/// The tail must be valid, & the `index` must be at most the `count`.
pub unsafe fn set_tail_unchecked(
    bytes: &mut Vec<u8>,
    ends: usize,
    count: usize,
    index: usize,
    value: &[u8],
) -> Result<(), DecodeError> {
    let Range { start, end }: Range<usize> = unsafe {
        let tail: &[u8] = bytes.get_unchecked(ends..);
        let range: Range<usize> =
            EncodedEndList::new_unchecked(tail, count + 1).range_unchecked(index, tail.len());
        ends + range.start..ends + range.end
    };
    let new_end: usize = start + value.len();
    if new_end != end {
        let old_len: usize = bytes.len();
        check_struct_len(old_len - (end - start) + value.len())?;
        for later in index..count {
            let offset: usize = ends + 4 * later;
            let later_end: usize = unsafe { decode_u32_unchecked(bytes, offset) } as usize;
            unsafe { encode_end_unchecked(later_end + new_end - end, bytes, offset) };
        }
        if new_end > end {
            bytes.reserve(new_end - end);
        }
        // The bytes after the entry move to where they go, which is within the capacity. The
        // vec gets its new length once the value is written, so each of its bytes is set.
        unsafe {
            let pointer: *mut u8 = bytes.as_mut_ptr();
            std::ptr::copy(pointer.add(end), pointer.add(new_end), old_len - end);
            std::ptr::copy_nonoverlapping(value.as_ptr(), pointer.add(start), value.len());
            bytes.set_len(old_len - (end - start) + value.len());
        }
    } else {
        unsafe {
            std::ptr::copy_nonoverlapping(
                value.as_ptr(),
                bytes.as_mut_ptr().add(start),
                value.len(),
            );
        }
    }
    Ok(())
}

/// Sets the entry of the optional field at the `index` of the tail to the `value`, & marks it present.
///
/// # Note
/// - The presence bit of the field is the `bit` of the byte at the `offset`.
/// - The entry is set as [set_tail_unchecked] sets it.
///
/// # Errors
/// Returns an error if the struct would be more than `u32::MAX` bytes.
///
/// # Safety
/// The tail must be valid, the `index` must be at most the `count`, & the presence bit must be valid.
pub unsafe fn set_present_tail_unchecked(
    bytes: &mut Vec<u8>,
    ends: usize,
    count: usize,
    index: usize,
    offset: usize,
    bit: u8,
    value: &[u8],
) -> Result<(), DecodeError> {
    unsafe { set_tail_unchecked(bytes, ends, count, index, value)? };
    unsafe { encode_bool_bit_unchecked(true, bytes, offset, bit) };
    Ok(())
}

/// Writes a value of the `len` with the `write` function, & gives its bytes to the `set` function.
///
/// # Note
/// - A short value is written on the stack, so it is set without a new vec.
/// - The value is whole before anything is set, so nothing is changed if it can't be written.
///
/// # Errors
/// Returns the error of the `set` function.
pub(crate) fn set_encoded<W, S>(len: usize, write: W, set: S) -> Result<(), DecodeError>
where
    W: FnOnce(&mut [u8]),
    S: FnOnce(&[u8]) -> Result<(), DecodeError>,
{
    /// The length of the longest value that is written on the stack.
    const SHORT: usize = 64;

    if len <= SHORT {
        let mut encoded: [u8; SHORT] = [0; SHORT];
        write(&mut encoded[..len]);
        set(&encoded[..len])
    } else {
        let mut encoded: Vec<u8> = vec![0; len];
        write(encoded.as_mut_slice());
        set(encoded.as_slice())
    }
}

/// Sets the `string` at the `index` of the tail of a variable-size struct to the `value`.
///
/// # Note
/// - The `count` of ends of the struct are at the `ends` offset.
///
/// # Errors
/// Returns an error if the struct would be more than `u32::MAX` bytes.
///
/// # Safety
/// The tail must be valid, & the `index` must be at most the `count`.
#[inline]
pub unsafe fn set_string_unchecked(
    bytes: &mut Vec<u8>,
    ends: usize,
    count: usize,
    index: usize,
    value: &str,
) -> Result<(), DecodeError> {
    unsafe { set_tail_unchecked(bytes, ends, count, index, value.as_bytes()) }
}

/// Writes the fixed-size struct `value` at the `offset`, or `size` bytes of zeros if it is absent.
///
/// # Safety
/// The `size` bytes at the `offset` must be within the `bytes`.
/// The encoding of the `value` must be the `size`.
#[inline]
pub unsafe fn encode_value_unchecked<T>(
    value: Option<&T>,
    bytes: &mut [u8],
    offset: usize,
    size: usize,
) where
    T: Source,
{
    let target: &mut [u8] = unsafe { bytes.get_unchecked_mut(offset..offset + size) };
    match value {
        Some(value) => {
            let len: usize = unsafe { value.encode_source_unchecked(target) };
            debug_assert_eq!(len, size);
        }
        None => target.fill(0),
    }
}

/// Writes the variable-size struct `value` at the `offset`, or nothing if it is absent.
///
/// Returns the offset after the value.
///
/// # Safety
/// The encoding of the `value` must be within the `bytes`.
#[inline]
pub unsafe fn encode_tail_value_unchecked<T>(
    value: Option<&T>,
    bytes: &mut [u8],
    offset: usize,
) -> usize
where
    T: Source,
{
    match value {
        Some(value) => {
            let target: &mut [u8] = unsafe { bytes.get_unchecked_mut(offset..) };
            offset + unsafe { value.encode_source_unchecked(target) }
        }
        None => offset,
    }
}

/// Gets the encoded length of the struct `value`, which is 0 if it is absent.
///
/// # Errors
/// Returns an error if the `value` can't be encoded.
#[inline]
pub fn struct_len<T>(value: Option<&T>) -> Result<usize, DecodeError>
where
    T: Source,
{
    match value {
        Some(value) => value.source_len(),
        None => Ok(0),
    }
}

/// Gets the encoded length of the struct `value`, with the `levels` that are left for it.
///
/// # Note
/// - The length of an absent `value` is 0.
/// - The length of a fixed-size struct is its size, so it is only gotten here for its levels.
///
/// # Errors
/// Returns an error if the `value` can't be encoded, or if it needs more than the `levels`.
#[inline]
pub fn struct_len_nested<T>(value: Option<&T>, levels: usize) -> Result<usize, DecodeError>
where
    T: Source,
{
    match value {
        Some(value) => value.source_len_nested(levels),
        None => Ok(0),
    }
}

/// Sets the struct at the `index` of the tail of a variable-size struct to the `value`.
///
/// # Note
/// - The `count` of ends of the variable-size struct are at the `ends` offset.
/// - An absent `value` is an empty entry.
/// - The struct with the tail is one that nothing holds.
/// - The `value` is a level below the first.
///
/// # Errors
/// - The `value` can't be encoded or needs too many levels.
/// - The struct would be more than `u32::MAX` bytes.
///
/// # Safety
/// The tail must be valid, & the `index` must be at most the `count`.
pub unsafe fn set_struct_unchecked<T>(
    bytes: &mut Vec<u8>,
    ends: usize,
    count: usize,
    index: usize,
    value: Option<&T>,
) -> Result<(), DecodeError>
where
    T: Source,
{
    set_encoded(
        struct_len_nested(value, FIELD_LEVELS)?,
        |target: &mut [u8]| {
            if let Some(value) = value {
                unsafe { value.encode_source_unchecked(target) };
            }
        },
        |encoded: &[u8]| unsafe { set_tail_unchecked(bytes, ends, count, index, encoded) },
    )
}

/// Gets the encoded length of the `list`.
///
/// # Note
/// - A slice of the sources of the elements is a [List].
///
/// # Errors
/// - An element can't be encoded.
/// - A list of variable-size elements would be more than `u32::MAX` bytes.
#[inline]
pub fn list_len<'l, S, L>(list: L) -> Result<usize, DecodeError>
where
    S: Source + 'l,
    L: Into<List<'l, S>>,
{
    list.into().encoded_len()
}

/// Gets the encoded length of the `list`, with the `levels` that are left for each element.
///
/// # Note
/// - A list isn't a level, so its elements have the `levels` of what holds it.
/// - The levels of an element are only counted when the most levels of its type don't fit.
///
/// # Errors
/// - An element can't be encoded or needs more than the `levels`.
/// - A list of variable-size elements would be more than `u32::MAX` bytes.
#[inline]
pub fn list_len_nested<'l, S, L>(list: L, levels: usize) -> Result<usize, DecodeError>
where
    S: Source + 'l,
    L: Into<List<'l, S>>,
{
    list.into().encoded_len_nested(levels)
}

/// Gets the size of each element of a list of the sources `T` when they are stored back to back.
///
/// Returns `None` when they are stored after their count.
///
/// # Note
/// - The size is never 0.
/// - The count of elements of no size can't come from the length of the bytes.
/// - Elements of no size are stored like variable-size elements.
/// - The ends of elements of no size bound their count by the length of the bytes.
pub(crate) const fn packed_size<T>() -> Option<usize>
where
    T: Source,
{
    match T::SIZE {
        Some(0) | None => None,
        Some(size) => Some(size),
    }
}

/// Gets the encoded length of the list of the `elements`, with every level left for each.
///
/// # Note
/// - The `elements` are the sources `T` or borrows of them.
/// - The length of back-to-back elements is their count times their size.
/// - Back-to-back elements are only gone through for a type with more levels than a value nests.
pub(crate) fn elements_len<T, I>(elements: I) -> Result<usize, DecodeError>
where
    T: Source,
    I: ExactSizeIterator,
    I::Item: Borrow<T>,
{
    let count: usize = elements.len();
    match packed_size::<T>() {
        Some(_) if !is_within_levels(MAX_NESTED_LEVELS, T::LEVELS) => {
            elements_len_nested::<T, I>(elements, MAX_NESTED_LEVELS)
        }
        Some(size) => count.checked_mul(size).ok_or(DecodeError::TooLarge),
        None if count == 0 => Ok(0),
        None => {
            let mut len: usize = count.checked_mul(4).ok_or(DecodeError::TooLarge)?;
            for element in elements {
                len = len
                    .checked_add(element.borrow().source_len()?)
                    .ok_or(DecodeError::TooLarge)?;
            }
            if len > u32::MAX as usize {
                Err(DecodeError::TooLarge)
            } else {
                Ok(len)
            }
        }
    }
}

/// Gets the encoded length of the list of the `elements`, with the `levels` left for each.
///
/// # Note
/// - The `elements` are the sources `T` or borrows of them.
/// - The levels of an element are only counted when the most levels of its type don't fit.
/// - An element whose levels are counted is gone through, also when its length is its size.
pub(crate) fn elements_len_nested<T, I>(elements: I, levels: usize) -> Result<usize, DecodeError>
where
    T: Source,
    I: ExactSizeIterator,
    I::Item: Borrow<T>,
{
    if is_within_levels(levels, T::LEVELS) {
        return elements_len::<T, I>(elements);
    }
    let count: usize = elements.len();
    if count == 0 {
        return Ok(0);
    }
    let is_packed: bool = packed_size::<T>().is_some();
    let mut len: usize = if is_packed {
        0
    } else {
        count.checked_mul(4).ok_or(DecodeError::TooLarge)?
    };
    for element in elements {
        len = len
            .checked_add(element.borrow().source_len_nested(levels)?)
            .ok_or(DecodeError::TooLarge)?;
    }
    if !is_packed && len > u32::MAX as usize {
        Err(DecodeError::TooLarge)
    } else {
        Ok(len)
    }
}

/// Writes the `list` at the `offset`. Returns the offset after it.
///
/// # Note
/// - Fixed-size elements are back to back.
/// - Variable-size elements follow their count & their [EndList](crate::io::EncodedEndList).
/// - Elements of no size are written like variable-size elements.
/// - A slice of the sources of the elements is a [List].
///
/// # Safety
/// The encoding of the `list` must be within the `bytes`.
/// The length of the encoding must be one that [list_len] gives.
#[inline]
pub unsafe fn encode_list_unchecked<'l, S, L>(list: L, bytes: &mut [u8], offset: usize) -> usize
where
    S: Source + 'l,
    L: Into<List<'l, S>>,
{
    unsafe { list.into().encode_unchecked(bytes, offset) }
}

/// Writes the plain `elements` back to back to the start of the `target`. Returns their length.
///
/// # Note
/// - The bytes of a plain element are its encoding on a little-endian target, so they are copied.
/// - On any other target the elements are written one at a time.
///
/// # Safety
/// The encoded elements must be within the `target`.
/// The type `T` must be plain:
/// - A value of `T` is as large as its encoding & has no padding.
/// - On a little-endian target the bytes of a value of `T` in memory are its encoding.
pub unsafe fn encode_plain_elements_unchecked<T>(elements: &[T], target: &mut [u8]) -> usize
where
    T: Element + Copy,
{
    let len: usize = std::mem::size_of_val(elements);
    debug_assert!(T::SIZE == Some(std::mem::size_of::<T>()));
    debug_assert!(len <= target.len());

    if cfg!(target_endian = "little") {
        unsafe {
            std::ptr::copy_nonoverlapping(elements.as_ptr().cast::<u8>(), target.as_mut_ptr(), len);
        }
    } else {
        let mut end: usize = 0;
        for element in elements {
            let target: &mut [u8] = unsafe { target.get_unchecked_mut(end..) };
            end += unsafe { element.encode_element_unchecked(target) };
        }
        debug_assert_eq!(end, len);
    }
    len
}

/// Writes the list of the `elements` at the `offset`. Returns the offset after it.
///
/// # Note
/// - The `elements` are the sources `T` or borrows of them.
///
/// # Safety
/// The encoding of the list must be within the `bytes`.
/// The length of the encoding must be one that [elements_len] gives.
pub(crate) unsafe fn encode_elements_unchecked<T, I>(
    elements: I,
    bytes: &mut [u8],
    offset: usize,
) -> usize
where
    T: Source,
    I: ExactSizeIterator,
    I::Item: Borrow<T>,
{
    let count: usize = elements.len();
    if count == 0 {
        return offset;
    }
    let is_packed: bool = packed_size::<T>().is_some();
    let mut end: usize = offset;
    if !is_packed {
        unsafe { encode_end_unchecked(count, bytes, offset) };
        end += 4 * count;
    }
    for (index, element) in elements.enumerate() {
        let target: &mut [u8] = unsafe { bytes.get_unchecked_mut(end..) };
        end += unsafe { element.borrow().encode_source_unchecked(target) };
        if !is_packed && index + 1 < count {
            let ends: usize = offset + 4;
            unsafe { encode_end_unchecked(end - ends, bytes, ends + 4 * index) };
        }
    }
    end
}

/// Gets the encoded length of the `array`, which is 0 if it is absent.
///
/// # Errors
/// - An element can't be encoded.
/// - An array of variable-size elements would be more than `u32::MAX` bytes.
pub fn array_len<T, const N: usize>(array: Option<&[T; N]>) -> Result<usize, DecodeError>
where
    T: Source,
{
    match array {
        Some(array) => array_elements_len::<T, _>(array.iter()),
        None => Ok(0),
    }
}

/// Gets the encoded length of the `array`, with the `levels` that are left for each element.
///
/// # Note
/// - The length of an absent `array` is 0.
/// - An array isn't a level, so its elements have the `levels` of what holds it.
/// - The length of an array of fixed-size elements is its size.
/// - The length of a fixed-size array is only gotten here for its levels.
///
/// # Errors
/// - An element can't be encoded or needs more than the `levels`.
/// - An array of variable-size elements would be more than `u32::MAX` bytes.
pub fn array_len_nested<T, const N: usize>(
    array: Option<&[T; N]>,
    levels: usize,
) -> Result<usize, DecodeError>
where
    T: Source,
{
    match array {
        Some(array) => array_elements_len_nested::<T, _>(array.iter(), levels),
        None => Ok(0),
    }
}

/// Gets the encoded length of the `elements`, with every level left for each.
///
/// # Note
/// - The `elements` are stored without their count.
/// - The length of fixed-size elements is their count times their size.
/// - Fixed-size elements are only gone through for a type with more levels than a value nests.
fn array_elements_len<T, I>(elements: I) -> Result<usize, DecodeError>
where
    T: Source,
    I: ExactSizeIterator,
    I::Item: Borrow<T>,
{
    let count: usize = elements.len();
    match T::SIZE {
        Some(_) if T::IS_BIT => Ok(count.div_ceil(8)),
        Some(_) if !is_within_levels(MAX_NESTED_LEVELS, T::LEVELS) => {
            array_elements_len_nested(elements, MAX_NESTED_LEVELS)
        }
        Some(size) => count.checked_mul(size).ok_or(DecodeError::TooLarge),
        None => {
            let mut len: usize = 4 * count.saturating_sub(1);
            for element in elements {
                len = len
                    .checked_add(element.borrow().source_len()?)
                    .ok_or(DecodeError::TooLarge)?;
            }
            if len > u32::MAX as usize {
                Err(DecodeError::TooLarge)
            } else {
                Ok(len)
            }
        }
    }
}

/// Gets the encoded length of the `elements`, with the `levels` that are left for each.
///
/// # Note
/// - The `elements` are stored without their count.
/// - The levels of an element are only counted when the most levels of its type don't fit.
/// - An element whose levels are counted is gone through, also when its length is its size.
/// - An element that is a bit has no levels, so its levels always fit.
pub(crate) fn array_elements_len_nested<T, I>(
    elements: I,
    levels: usize,
) -> Result<usize, DecodeError>
where
    T: Source,
    I: ExactSizeIterator,
    I::Item: Borrow<T>,
{
    if is_within_levels(levels, T::LEVELS) {
        return array_elements_len(elements);
    }
    debug_assert!(!T::IS_BIT);

    let is_fixed_size: bool = T::SIZE.is_some();
    let mut len: usize = if is_fixed_size {
        0
    } else {
        4 * elements.len().saturating_sub(1)
    };
    for element in elements {
        len = len
            .checked_add(element.borrow().source_len_nested(levels)?)
            .ok_or(DecodeError::TooLarge)?;
    }
    if !is_fixed_size && len > u32::MAX as usize {
        Err(DecodeError::TooLarge)
    } else {
        Ok(len)
    }
}

/// Writes the `array` at the `offset`, or nothing if it is absent. Returns the offset after it.
///
/// # Note
/// - Fixed-size elements are back to back.
/// - `bool` elements are bits, 8 to a byte from its least significant bit.
/// - Variable-size elements follow their [EndList](crate::io::EncodedEndList).
/// - An array has no count, since its length is part of its type.
///
/// # Safety
/// The encoding of the `array` must be within the `bytes`.
/// The length of the encoding must be one that [array_len] gives.
pub unsafe fn encode_tail_array_unchecked<T, const N: usize>(
    array: Option<&[T; N]>,
    bytes: &mut [u8],
    offset: usize,
) -> usize
where
    T: Source,
{
    match array {
        Some(array) => unsafe {
            encode_array_elements_unchecked::<T, _>(array.iter(), bytes, offset)
        },
        None => offset,
    }
}

/// Writes the `elements` at the `offset`, without their count. Returns the offset after them.
///
/// # Safety
/// The encoding of the `elements` must be within the `bytes`.
/// The length of the encoding must be one that [array_elements_len] gives.
pub(crate) unsafe fn encode_array_elements_unchecked<T, I>(
    elements: I,
    bytes: &mut [u8],
    offset: usize,
) -> usize
where
    T: Source,
    I: ExactSizeIterator,
    I::Item: Borrow<T>,
{
    if T::IS_BIT {
        return unsafe { encode_bits_unchecked(elements, bytes, offset) };
    }
    let count: usize = elements.len();
    let is_fixed_size: bool = T::SIZE.is_some();
    let mut end: usize = offset;
    if !is_fixed_size {
        end += 4 * count.saturating_sub(1);
    }
    for (index, element) in elements.enumerate() {
        let target: &mut [u8] = unsafe { bytes.get_unchecked_mut(end..) };
        end += unsafe { element.borrow().encode_source_unchecked(target) };
        if !is_fixed_size && index + 1 < count {
            unsafe { encode_end_unchecked(end - offset, bytes, offset + 4 * index) };
        }
    }
    end
}

/// Writes the bit `elements` at the `offset`. Returns the offset after them.
///
/// # Note
/// - An element is a bit that is set when the byte it is in a list isn't 0.
/// - The bits after the last element are written as 0.
///
/// # Safety
/// The encoding of the `elements` must be within the `bytes`.
unsafe fn encode_bits_unchecked<T, I>(elements: I, bytes: &mut [u8], offset: usize) -> usize
where
    T: Source,
    I: ExactSizeIterator,
    I::Item: Borrow<T>,
{
    let end: usize = offset + elements.len().div_ceil(8);
    let target: &mut [u8] = unsafe { bytes.get_unchecked_mut(offset..end) };
    target.fill(0);
    for (index, element) in elements.enumerate() {
        let mut byte: [u8; 1] = [0];
        unsafe {
            element
                .borrow()
                .encode_source_unchecked(byte.as_mut_slice())
        };
        if byte[0] != 0 {
            target[index / 8] |= 1 << (index % 8);
        }
    }
    end
}

/// Sets the array at the `index` of the tail of a variable-size struct to the `array`.
///
/// # Note
/// - The `count` of ends of the variable-size struct are at the `ends` offset.
/// - An absent `array` is an empty entry.
/// - The struct with the tail is one that nothing holds.
/// - The elements of the `array` are a level below the first.
///
/// # Errors
/// - The `array` can't be encoded or needs too many levels.
/// - The struct would be more than `u32::MAX` bytes.
///
/// # Safety
/// The tail must be valid, & the `index` must be at most the `count`.
pub unsafe fn set_array_unchecked<T, const N: usize>(
    bytes: &mut Vec<u8>,
    ends: usize,
    count: usize,
    index: usize,
    array: Option<&[T; N]>,
) -> Result<(), DecodeError>
where
    T: Source,
{
    set_encoded(
        array_len_nested(array, FIELD_LEVELS)?,
        |target: &mut [u8]| {
            unsafe { encode_tail_array_unchecked(array, target, 0) };
        },
        |encoded: &[u8]| unsafe { set_tail_unchecked(bytes, ends, count, index, encoded) },
    )
}

/// Writes the fixed-size `array` at the `offset`, or `size` bytes of zeros if it is absent.
///
/// # Safety
/// The `size` bytes at the `offset` must be within the `bytes`.
/// The encoding of the `array` must be the `size`.
pub unsafe fn encode_array_unchecked<T, const N: usize>(
    array: Option<&[T; N]>,
    bytes: &mut [u8],
    offset: usize,
    size: usize,
) where
    T: Source,
{
    let target: &mut [u8] = unsafe { bytes.get_unchecked_mut(offset..offset + size) };
    match array {
        Some(array) => {
            let len: usize = unsafe { encode_tail_array_unchecked(Some(array), target, 0) };
            debug_assert_eq!(len, size);
        }
        None => target.fill(0),
    }
}

/// Sets the list at the `index` of the tail of a variable-size struct to the `list`.
///
/// # Note
/// - The `count` of ends of the variable-size struct are at the `ends` offset.
/// - The struct with the tail is one that nothing holds.
/// - The elements of the `list` are a level below the first.
///
/// # Errors
/// - The `list` can't be encoded or needs too many levels.
/// - The struct would be more than `u32::MAX` bytes.
///
/// # Safety
/// The tail must be valid, & the `index` must be at most the `count`.
pub unsafe fn set_list_unchecked<T>(
    bytes: &mut Vec<u8>,
    ends: usize,
    count: usize,
    index: usize,
    list: &[T],
) -> Result<(), DecodeError>
where
    T: Element,
{
    set_encoded(
        list_len_nested(list, FIELD_LEVELS)?,
        |target: &mut [u8]| {
            unsafe { encode_list_unchecked(list, target, 0) };
        },
        |encoded: &[u8]| unsafe { set_tail_unchecked(bytes, ends, count, index, encoded) },
    )
}

/// Gets the encoded length of the `map`, which is 0 if it is absent or empty.
///
/// # Note
/// - A borrow of a `BTreeMap` & a slice of entries are each a [Map].
///
/// # Errors
/// - A key or a value can't be encoded.
/// - The keys of a slice aren't in order.
/// - The keys would end past `u32::MAX` bytes.
/// - Variable-size values would be more than `u32::MAX` bytes.
#[inline]
pub fn map_len<'m, K, V, M>(map: Option<M>) -> Result<usize, DecodeError>
where
    K: Source + Ord + 'm,
    V: Source + 'm,
    M: Into<Map<'m, K, V>>,
{
    match map {
        Some(map) => map.into().encoded_len(),
        None => Ok(0),
    }
}

/// Gets the encoded length of the `map`, with the `levels` that are left for each key & value.
///
/// # Note
/// - The length of an absent or empty `map` is 0.
/// - A map isn't a level, so its keys & values have the `levels` of what holds it.
///
/// # Errors
/// - A key or a value can't be encoded or needs more than the `levels`.
/// - The keys of a slice aren't in order.
/// - The keys would end past `u32::MAX` bytes.
/// - Variable-size values would be more than `u32::MAX` bytes.
#[inline]
pub fn map_len_nested<'m, K, V, M>(map: Option<M>, levels: usize) -> Result<usize, DecodeError>
where
    K: Source + Ord + 'm,
    V: Source + 'm,
    M: Into<Map<'m, K, V>>,
{
    match map {
        Some(map) => map.into().encoded_len_nested(levels),
        None => Ok(0),
    }
}

/// Writes the `map` at the `offset`, or nothing if it is absent or empty.
///
/// Returns the offset after the map.
///
/// # Note
/// - A map is the offset where its keys end, then its keys as a list & its values.
/// - The values are stored like an array with the length of the number of keys.
/// - The values have no count of their own.
/// - The keys of a `BTreeMap` are in the order of their type, as the format needs.
///
/// # Safety
/// The encoding of the `map` must be within the `bytes`.
/// The length of the encoding must be one that [map_len] gives.
#[inline]
pub unsafe fn encode_map_unchecked<'m, K, V, M>(
    map: Option<M>,
    bytes: &mut [u8],
    offset: usize,
) -> usize
where
    K: Source + Ord + 'm,
    V: Source + 'm,
    M: Into<Map<'m, K, V>>,
{
    match map {
        Some(map) => unsafe { map.into().encode_unchecked(bytes, offset) },
        None => offset,
    }
}

/// Sets the map at the `index` of the tail of a variable-size struct to the `map`.
///
/// # Note
/// - The `count` of ends of the variable-size struct are at the `ends` offset.
/// - An absent `map` is an empty entry.
/// - The struct with the tail is one that nothing holds.
/// - The keys & the values of the `map` are a level below the first.
///
/// # Errors
/// - The `map` can't be encoded or needs too many levels.
/// - The struct would be more than `u32::MAX` bytes.
///
/// # Safety
/// The tail must be valid, & the `index` must be at most the `count`.
pub unsafe fn set_map_unchecked<K, V>(
    bytes: &mut Vec<u8>,
    ends: usize,
    count: usize,
    index: usize,
    map: Option<&BTreeMap<K, V>>,
) -> Result<(), DecodeError>
where
    K: Element,
    V: Element,
{
    let map: Option<Map<'_, K, V>> = map.map(Map::from);
    set_encoded(
        map_len_nested(map, FIELD_LEVELS)?,
        |target: &mut [u8]| {
            unsafe { encode_map_unchecked(map, target, 0) };
        },
        |encoded: &[u8]| unsafe { set_tail_unchecked(bytes, ends, count, index, encoded) },
    )
}
