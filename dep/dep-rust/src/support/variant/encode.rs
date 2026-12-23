use crate::Error;
use crate::io::Source;
use crate::support::encode_u16_unchecked;
use crate::variant::VariantRef;
use core::num::NonZeroU16;

/// Gets the encoded length of a variant that holds a case with the `value`.
///
/// # Errors
/// - The `value` can't be encoded.
/// - The variant would be more than `u32::MAX` bytes.
pub fn variant_len<T>(value: &T) -> Result<usize, Error>
where
    T: Source + ?Sized,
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
pub fn variant_len_nested<T>(value: &T, levels: usize) -> Result<usize, Error>
where
    T: Source + ?Sized,
{
    variant_bytes_len(value.source_len_nested(levels)?)
}

/// Gets the encoded length of a variant that holds a case with a value of the `len`.
///
/// # Errors
/// Returns an error if the variant would be more than `u32::MAX` bytes.
pub const fn variant_bytes_len(len: usize) -> Result<usize, Error> {
    match len.checked_add(VariantRef::TAG_SIZE) {
        Some(len) if len <= u32::MAX as usize => Ok(len),
        _ => Err(Error::TooLarge),
    }
}

/// Encodes the variant of the case with the `tag` and the `value` to the start of the `target`.
///
/// Returns the length of the variant.
///
/// # Safety
/// The length of the `value` is `Ok`, and the encoded variant must be within the `target`.
pub unsafe fn encode_variant_unchecked<T>(tag: NonZeroU16, value: &T, target: &mut [u8]) -> usize
where
    T: Source + ?Sized,
{
    unsafe { encode_u16_unchecked(tag.get(), target, 0) };
    let value_target: &mut [u8] = unsafe { target.get_unchecked_mut(VariantRef::TAG_SIZE..) };
    VariantRef::TAG_SIZE + unsafe { value.encode_source_unchecked(value_target) }
}

/// Encodes the variant of the case with the `tag` and the `value` to the start of the `target`.
///
/// Returns the length of the variant.
///
/// # Note
/// - The `value` is the encoded bytes of the value of the case.
///
/// # Safety
/// The encoded variant must be within the `target`.
pub unsafe fn encode_variant_bytes_unchecked(
    tag: NonZeroU16,
    value: &[u8],
    target: &mut [u8],
) -> usize {
    unsafe { encode_u16_unchecked(tag.get(), target, 0) };
    unsafe {
        core::ptr::copy_nonoverlapping(
            value.as_ptr(),
            target.as_mut_ptr().add(VariantRef::TAG_SIZE),
            value.len(),
        );
    }
    VariantRef::TAG_SIZE + value.len()
}
