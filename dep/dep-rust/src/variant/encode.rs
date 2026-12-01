use crate::DecodeError;
use crate::build::Source;
use crate::io::{FIELD_LEVELS, cmp_le_bytes, encode_u16_unchecked};
use crate::variant::VariantRef;
use std::cmp::Ordering;

/// Gets the encoded length of a variant that holds a case with the `value`.
///
/// # Errors
/// - The `value` can't be encoded.
/// - The variant would be more than `u32::MAX` bytes.
pub fn variant_len<T>(value: &T) -> Result<usize, DecodeError>
where
    T: Source,
{
    variant_bytes_len(value.source_len()?)
}

/// Gets the encoded length of a variant that holds a case with the `value`.
///
/// # Note
/// - The `levels` are the ones that are left for the `value`.
///
/// # Errors
/// - The `value` can't be encoded or needs more than the `levels`.
/// - The variant would be more than `u32::MAX` bytes.
pub fn variant_len_nested<T>(value: &T, levels: usize) -> Result<usize, DecodeError>
where
    T: Source,
{
    variant_bytes_len(value.source_len_nested(levels)?)
}

/// Gets the encoded length of a variant that holds a case with a value of the `len`.
///
/// # Errors
/// Returns an error if the variant would be more than `u32::MAX` bytes.
pub const fn variant_bytes_len(len: usize) -> Result<usize, DecodeError> {
    match len.checked_add(VariantRef::TAG_SIZE) {
        Some(len) if len <= u32::MAX as usize => Ok(len),
        _ => Err(DecodeError::TooLarge),
    }
}

/// Encodes the variant of the case with the `tag` & the `value` to the start of the `target`.
///
/// Returns the length of the variant.
///
/// # Safety
/// The encoded variant must be within the `target`, & the `tag` must not be 0.
pub unsafe fn encode_variant_unchecked<T>(tag: u16, value: &T, target: &mut [u8]) -> usize
where
    T: Source,
{
    debug_assert!(tag != 0);

    unsafe { encode_u16_unchecked(tag, target, 0) };
    let value_target: &mut [u8] = unsafe { target.get_unchecked_mut(VariantRef::TAG_SIZE..) };
    VariantRef::TAG_SIZE + unsafe { value.encode_source_unchecked(value_target) }
}

/// Encodes the variant of the case with the `tag` & the `value` to the start of the `target`.
///
/// Returns the length of the variant.
///
/// # Note
/// - The `value` is the encoded bytes of the value of the case.
///
/// # Safety
/// The encoded variant must be within the `target`, & the `tag` must not be 0.
pub unsafe fn encode_variant_bytes_unchecked(tag: u16, value: &[u8], target: &mut [u8]) -> usize {
    debug_assert!(tag != 0);

    unsafe { encode_u16_unchecked(tag, target, 0) };
    unsafe {
        std::ptr::copy_nonoverlapping(
            value.as_ptr(),
            target.as_mut_ptr().add(VariantRef::TAG_SIZE),
            value.len(),
        );
    }
    VariantRef::TAG_SIZE + value.len()
}

/// Replaces the `bytes` of a variant with the encoded `case`.
///
/// # Note
/// - The `case` is a builder of a case of the variant.
/// - The allocation of the `bytes` is kept.
///
/// # Errors
/// Returns an error if the `case` can't be encoded, & then the `bytes` are left as they were.
pub fn set_variant<S>(bytes: &mut Vec<u8>, case: &S) -> Result<(), DecodeError>
where
    S: Source,
{
    let len: usize = case.source_len()?;
    bytes.clear();
    bytes.resize(len, 0);
    unsafe { case.encode_source_unchecked(bytes.as_mut_slice()) };
    Ok(())
}

/// Replaces the `bytes` of a variant with the case with the `tag` & the `value`.
///
/// # Note
/// - The variant is one that nothing holds, so the `value` is a level below the first.
/// - The allocation of the `bytes` is kept.
///
/// # Errors
/// - The `value` can't be encoded or needs too many levels, & then the `bytes` are left as they were.
/// - The variant would be more than `u32::MAX` bytes.
///
/// # Panics
/// Panics in a debug build if the `tag` is 0.
pub fn set_case<S>(bytes: &mut Vec<u8>, tag: u16, value: &S) -> Result<(), DecodeError>
where
    S: Source,
{
    let len: usize = variant_len_nested(value, FIELD_LEVELS)?;
    bytes.clear();
    bytes.resize(len, 0);
    unsafe { encode_variant_unchecked(tag, value, bytes.as_mut_slice()) };
    Ok(())
}

/// Compares the tag numbers `a` & `b` of two variants by their encoded bytes.
#[inline]
#[must_use]
pub fn cmp_tags(a: u16, b: u16) -> Ordering {
    cmp_le_bytes(u64::from(a), u64::from(b), VariantRef::TAG_SIZE)
}
