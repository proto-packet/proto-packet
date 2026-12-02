use crate::Error;
use crate::io::Source;
use crate::support::{
    FIELD_LEVELS, encode_u16_unchecked, encode_variant_unchecked, variant_len_nested,
};
use crate::variant::VariantRef;
use std::collections::TryReserveError;
use std::num::NonZeroU16;

/// Replaces the `bytes` of a variant with the case with the `tag` & the `value`.
///
/// # Note
/// - The variant is one that nothing holds, so the `value` is a level below the first.
/// - The allocation of the `bytes` is kept.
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
    bytes
        .try_reserve(len.saturating_sub(bytes.len()))
        .map_err(|_: TryReserveError| Error::TooLarge)?;
    bytes.clear();
    bytes.resize(len, 0);
    unsafe { encode_variant_unchecked(tag, value, bytes.as_mut_slice()) };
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
