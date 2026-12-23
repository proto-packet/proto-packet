use crate::Error;
use crate::io::{EncodedEndList, Source};
use crate::support::{
    STACK_LEN, check_len_at, check_struct_len, decode_u32_unchecked, encode_bool_bit_unchecked,
    encode_end_unchecked,
};
use alloc::collections::TryReserveError;
use alloc::vec::Vec;
use core::ops::Range;

/// Checks the tail of a variable-size struct, where the `count` of ends are at the `ends` offset.
///
/// # Errors
/// - The `bytes` are shorter than the end list or longer than `u32::MAX`.
/// - An end is before the end list ends or before the end ahead of it.
/// - An end is past the `bytes`.
#[inline]
pub fn check_tail(bytes: &[u8], ends: usize, count: usize) -> Result<(), Error> {
    check_struct_len(bytes.len())?;
    check_len_at(bytes, ends, EncodedEndList::END_SIZE.saturating_mul(count))?;
    EncodedEndList::validate(unsafe { bytes.get_unchecked(ends..) }, count + 1)
}

/// Checks the tail `entry` of an absent field is empty.
///
/// # Errors
/// Returns an error if the `entry` is not empty.
#[inline]
pub const fn check_absent_entry(entry: &[u8]) -> Result<(), Error> {
    if entry.is_empty() {
        Ok(())
    } else {
        Err(Error::InvalidOptional)
    }
}

/// Reads the entry at the `index` of the tail of a variable-size struct.
///
/// # Note
/// - The `count` of ends of the struct are at the `ends` offset.
///
/// # Safety
/// The tail must be valid, and the `index` must be at most the `count`.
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
/// The tail must be valid, and the `index` must be at most the `count`.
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

/// Sets the entry at the `index` of the tail of a variable-size struct to an empty entry.
///
/// # Note
/// - The `count` of ends of the struct are at the `ends` offset.
/// - The struct gets shorter or keeps its length, so nothing is allocated.
///
/// # Safety
/// - The tail must be valid, and the `index` must be at most the `count`.
/// - The field at the `index` must be optional.
pub unsafe fn clear_tail_unchecked(bytes: &mut Vec<u8>, ends: usize, count: usize, index: usize) {
    let result: Result<(), Error> = unsafe { set_tail_unchecked(bytes, ends, count, index, &[]) };
    debug_assert!(result.is_ok());
}

/// Sets the entry at the `index` of the tail of a variable-size struct to the `value`.
///
/// # Note
/// - The `count` of ends of the struct are at the `ends` offset.
/// - A `value` as long as the entry was is written over it.
/// - A `value` of another length changes the length of the `bytes`.
/// - A change of length moves the bytes after the entry once, and changes the ends after it.
/// - The bytes are reserved before anything changes, so an error leaves them as they were.
/// - A message has the same tail after its high tags, so its setters use this too.
///
/// # Errors
/// Returns an error if the struct would be more than `u32::MAX` bytes, or can't be allocated.
///
/// # Safety
/// - The tail must be valid, and the `index` must be at most the `count`.
/// - The `value` must be a valid entry for the field at the `index`.
pub unsafe fn set_tail_unchecked(
    bytes: &mut Vec<u8>,
    ends: usize,
    count: usize,
    index: usize,
    value: &[u8],
) -> Result<(), Error> {
    let Range { start, end }: Range<usize> = unsafe {
        let tail: &[u8] = bytes.get_unchecked(ends..);
        let range: Range<usize> =
            EncodedEndList::new_unchecked(tail, count + 1).range_unchecked(index, tail.len());
        ends + range.start..ends + range.end
    };
    let old_len: usize = end - start;
    if value.len() == old_len {
        unsafe { bytes.get_unchecked_mut(start..end) }.copy_from_slice(value);
        return Ok(());
    }
    let new_len: usize = (bytes.len() - old_len)
        .checked_add(value.len())
        .ok_or(Error::TooLarge)
        .and_then(check_struct_len)?;
    bytes
        .try_reserve(new_len.saturating_sub(bytes.len()))
        .map_err(|_: TryReserveError| Error::TooLarge)?;
    for later in index..count {
        let offset: usize = ends + EncodedEndList::END_SIZE * later;
        let later_end: usize = unsafe { decode_u32_unchecked(bytes, offset) } as usize;
        let updated_end: usize = if value.len() >= old_len {
            later_end + (value.len() - old_len)
        } else {
            later_end - (old_len - value.len())
        };
        unsafe { encode_end_unchecked(updated_end, bytes, offset) };
    }
    let old_total: usize = bytes.len();
    let new_end: usize = start + value.len();
    if new_len > old_total {
        bytes.resize(new_len, 0);
        bytes.copy_within(end..old_total, new_end);
        bytes[start..new_end].copy_from_slice(value);
    } else {
        bytes.copy_within(end..old_total, new_end);
        bytes[start..new_end].copy_from_slice(value);
        bytes.truncate(new_len);
    }
    Ok(())
}

/// Sets the entry of the optional field at the `index` of the tail to the `value`, and marks it
/// present.
///
/// # Note
/// - The presence bit of the field is the `bit` of the byte at the `offset`.
/// - The entry is set as [set_tail_unchecked] sets it.
///
/// # Errors
/// Returns an error if the struct would be more than `u32::MAX` bytes, or can't be allocated.
///
/// # Safety
/// - The tail must be valid, and the `index` must be at most the `count`.
/// - The `value` must be a valid entry for the field at the `index`.
/// - The byte at the `offset` must be in the header, and the `bit` must be less than 8.
pub unsafe fn set_present_tail_unchecked(
    bytes: &mut Vec<u8>,
    ends: usize,
    count: usize,
    index: usize,
    offset: usize,
    bit: u8,
    value: &[u8],
) -> Result<(), Error> {
    unsafe { set_tail_unchecked(bytes, ends, count, index, value)? };
    unsafe { encode_bool_bit_unchecked(true, bytes, offset, bit) };
    Ok(())
}

/// Writes the `value` of the `len`, and gives its bytes to the `set` function.
///
/// # Note
/// - A value that already is its encoding is given as it is. (see [Source::source_bytes])
/// - A short value is written on the stack, so it is set without a new vec.
/// - The value is whole before anything is set, so nothing is changed if it can't be written.
///
/// # Errors
/// Returns the error of the `set` function.
///
/// # Safety
/// The `len` is the length of the `value`.
pub(crate) unsafe fn set_encoded<S, F>(value: &S, len: usize, set: F) -> Result<(), Error>
where
    S: Source + ?Sized,
    F: FnOnce(&[u8]) -> Result<(), Error>,
{
    if let Some(encoded) = value.source_bytes() {
        set(encoded)
    } else if len <= STACK_LEN {
        let mut encoded: [u8; STACK_LEN] = [0; STACK_LEN];
        unsafe { value.encode_source_unchecked(&mut encoded[..len]) };
        set(&encoded[..len])
    } else {
        let mut encoded: Vec<u8> = Vec::new();
        encoded
            .try_reserve_exact(len)
            .map_err(|_: TryReserveError| Error::TooLarge)?;
        encoded.resize(len, 0);
        unsafe { value.encode_source_unchecked(encoded.as_mut_slice()) };
        set(encoded.as_slice())
    }
}
