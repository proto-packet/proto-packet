use crate::Error;
use crate::io::Source;
use crate::support::{
    FIELD_LEVELS, STACK_LEN, encode_u16_unchecked, encode_variant_bytes_unchecked,
    encode_variant_unchecked, variant_len_nested,
};
use crate::variant::VariantRef;
use alloc::collections::TryReserveError;
use alloc::vec::Vec;
use core::num::NonZeroU16;

/// Replaces the `bytes` of a variant with the case with the `tag` and the `value`.
///
/// # Note
/// - The variant is one that nothing holds, so the `value` is a level below the first.
/// - The allocation of the `bytes` is kept when the encoded variant fits on the stack or borrows.
/// - The `value` is encoded before the `bytes` change, so a panic leaves the `bytes` valid.
///
/// # Errors
/// - The `value` can't be encoded or needs too many levels.
/// - The variant would be more than `u32::MAX` bytes, or can't be allocated.
/// - The `bytes` are left as they were on an error.
pub fn set_case<S>(bytes: &mut Vec<u8>, tag: NonZeroU16, value: &S) -> Result<(), Error>
where
    S: Source + ?Sized,
{
    let len: usize = variant_len_nested(value, FIELD_LEVELS)?;
    if let Some(encoded) = value.source_bytes() {
        debug_assert_eq!(len, VariantRef::TAG_SIZE + encoded.len());

        bytes
            .try_reserve(len.saturating_sub(bytes.len()))
            .map_err(|_: TryReserveError| Error::TooLarge)?;
        bytes.clear();
        bytes.resize(len, 0);
        unsafe { encode_variant_bytes_unchecked(tag, encoded, bytes.as_mut_slice()) };
        return Ok(());
    }
    if len <= STACK_LEN {
        let mut encoded: [u8; STACK_LEN] = [0; STACK_LEN];
        unsafe { encode_variant_unchecked(tag, value, &mut encoded[..len]) };
        bytes
            .try_reserve(len.saturating_sub(bytes.len()))
            .map_err(|_: TryReserveError| Error::TooLarge)?;
        bytes.clear();
        bytes.extend_from_slice(&encoded[..len]);
        return Ok(());
    }
    let mut encoded: Vec<u8> = Vec::new();
    encoded
        .try_reserve_exact(len)
        .map_err(|_: TryReserveError| Error::TooLarge)?;
    encoded.resize(len, 0);
    unsafe { encode_variant_unchecked(tag, value, encoded.as_mut_slice()) };
    *bytes = encoded;
    Ok(())
}

/// Replaces the `bytes` of a variant with the case with the `tag`, which has no value.
///
/// # Note
/// - The variant is only the tag, which fits the allocation of the `bytes` of any variant.
pub fn set_empty_case(bytes: &mut Vec<u8>, tag: NonZeroU16) {
    bytes.clear();
    bytes.resize(VariantRef::TAG_SIZE, 0);
    unsafe { encode_u16_unchecked(tag.get(), bytes.as_mut_slice(), 0) };
}
