use crate::Error;
use crate::build::Map;
use crate::io::{MapRef, Source};
use crate::support::{
    array_elements_len_nested, elements_len_nested, encode_array_elements_unchecked,
    encode_end_unchecked, encode_sources_unchecked,
};
use std::borrow::Borrow;

/// Gets the encoded length of the `map`, which is 0 if it is absent or empty.
///
/// # Note
/// - A borrow of a `BTreeMap` & a slice of entries are each a [Map].
///
/// # Errors
/// - A key or a value can't be encoded.
/// - The keys of a slice or of a mapped map aren't in order.
/// - The keys would end past `u32::MAX` bytes.
/// - Variable-size values would be more than `u32::MAX` bytes.
#[inline]
pub(crate) fn map_len<'m, K, V, M>(map: Option<M>) -> Result<usize, Error>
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
/// - The keys of a slice or of a mapped map aren't in order.
/// - The keys would end past `u32::MAX` bytes.
/// - Variable-size values would be more than `u32::MAX` bytes.
#[inline]
pub(crate) fn map_len_nested<'m, K, V, M>(map: Option<M>, levels: usize) -> Result<usize, Error>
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
pub(crate) unsafe fn encode_map_unchecked<'m, K, V, M>(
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

/// Gets the encoded length of the map of the `keys` & the `values`.
///
/// # Note
/// - The `values` are in the order of the `keys`.
/// - Each key & value has the `levels` that are left.
/// - A map without entries has no bytes.
///
/// # Errors
/// - A key or a value can't be encoded or needs more than the `levels`.
/// - The keys would end past `u32::MAX` bytes.
/// - Variable-size values would be more than `u32::MAX` bytes.
pub(crate) fn entries_len_nested<K, V, IK, IV>(
    keys: IK,
    values: IV,
    levels: usize,
) -> Result<usize, Error>
where
    K: Source,
    V: Source,
    IK: ExactSizeIterator,
    IK::Item: Borrow<K>,
    IV: ExactSizeIterator,
    IV::Item: Borrow<V>,
{
    if keys.len() == 0 {
        return Ok(0);
    }
    let keys_end: usize = elements_len_nested::<K, _>(keys, levels)?
        .checked_add(MapRef::<K::Native, V::Native>::KEYS_END_SIZE)
        .filter(|keys_end: &usize| *keys_end <= u32::MAX as usize)
        .ok_or(Error::TooLarge)?;
    keys_end
        .checked_add(array_elements_len_nested::<V, _>(values, levels)?)
        .ok_or(Error::TooLarge)
}

/// Writes the map of the `keys` & the `values` at the `offset`. Returns the offset after it.
///
/// # Note
/// - The `values` are in the order of the `keys`.
/// - A map is the offset where its keys end, then its keys as a list & its values.
/// - The values are stored like an array as long as the keys, so they have no count of their own.
///
/// # Safety
/// - The encoding of the map must be within the `bytes`.
/// - The length of the encoding must be one that [entries_len_nested] gives.
pub(crate) unsafe fn encode_entries_unchecked<K, V, IK, IV>(
    keys: IK,
    values: IV,
    bytes: &mut [u8],
    offset: usize,
) -> usize
where
    K: Source,
    V: Source,
    IK: ExactSizeIterator,
    IK::Item: Borrow<K>,
    IV: ExactSizeIterator,
    IV::Item: Borrow<V>,
{
    if keys.len() == 0 {
        return offset;
    }
    let keys_start: usize = offset + MapRef::<K::Native, V::Native>::KEYS_END_SIZE;
    let keys_end: usize = unsafe { encode_sources_unchecked::<K, _>(keys, bytes, keys_start) };
    unsafe { encode_end_unchecked(keys_end - offset, bytes, offset) };
    unsafe { encode_array_elements_unchecked::<V, _>(values, bytes, keys_end) }
}
