use crate::Error;
use crate::io::{BitsetRef, Element, EncodedEndList, ListRef, MapRef, Source};
use crate::support::{
    array_elements_len_nested, check_struct_len, elements_len_nested,
    encode_array_elements_unchecked, encode_end_unchecked, encode_sources_unchecked,
    is_within_levels,
};
use core::borrow::Borrow;

/// Gets the encoded length of the map of the `keys` and the `values`.
///
/// # Note
/// - The `values` are in the order of the `keys`.
/// - Each key and value has the `levels` that are left.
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
    let keys_end: usize = check_struct_len(
        elements_len_nested::<K, _>(keys, levels)?
            .checked_add(MapRef::<K::Native, V::Native>::KEYS_END_SIZE)
            .ok_or(Error::TooLarge)?,
    )?;
    keys_end
        .checked_add(array_elements_len_nested::<V, _>(values, levels)?)
        .ok_or(Error::TooLarge)
}

/// Gets the encoded length of map `entries` in a single pass, checking strict key order.
///
/// # Errors
/// - Two consecutive keys are not strictly increasing.
/// - A key or a value can't be encoded or needs more than the `levels`.
/// - The keys would end past `u32::MAX` bytes.
/// - Variable-size values would be more than `u32::MAX` bytes.
pub(crate) fn ordered_entries_len_nested<K, V, BK, BV, I>(
    mut entries: I,
    levels: usize,
) -> Result<usize, Error>
where
    K: Source + Ord,
    V: Source,
    BK: Borrow<K>,
    BV: Borrow<V>,
    I: ExactSizeIterator<Item = (BK, BV)>,
{
    let count: usize = entries.len();
    let Some((mut previous_key, first_value)) = entries.next() else {
        return Ok(0);
    };
    let key_counted: bool = !is_within_levels(levels, K::Native::LEVELS);
    let key_packed: Option<usize> = ListRef::<K::Native>::PACKED_SIZE;
    let measure_key_each: bool = !K::Native::IS_BIT && (key_packed.is_none() || key_counted);
    let measure_key = |key: &K| -> Result<usize, Error> {
        if key_counted {
            key.source_len_nested(levels)
        } else {
            key.source_len()
        }
    };

    let val_counted: bool = !is_within_levels(levels, V::Native::LEVELS);
    let val_size: Option<usize> = V::Native::SIZE;
    let measure_val_each: bool = !V::Native::IS_BIT && (val_size.is_none() || val_counted);
    let measure_val = |value: &V| -> Result<usize, Error> {
        if val_counted {
            value.source_len_nested(levels)
        } else {
            value.source_len()
        }
    };

    let mut keys_total: usize = if measure_key_each {
        measure_key(previous_key.borrow())?
    } else {
        0
    };
    let mut vals_total: usize = if measure_val_each {
        measure_val(first_value.borrow())?
    } else {
        0
    };

    for (key, value) in entries {
        if !(previous_key.borrow() < key.borrow()) {
            return Err(Error::InvalidMap);
        }
        if measure_key_each {
            keys_total = keys_total
                .checked_add(measure_key(key.borrow())?)
                .ok_or(Error::TooLarge)?;
        }
        if measure_val_each {
            vals_total = vals_total
                .checked_add(measure_val(value.borrow())?)
                .ok_or(Error::TooLarge)?;
        }
        previous_key = key;
    }

    let keys_len: usize = if K::Native::IS_BIT {
        let len: usize = BitsetRef::encoded_len_of(count);
        if len > BitsetRef::MAX_BYTES {
            return Err(Error::TooLarge);
        }
        len
    } else {
        match key_packed {
            Some(size) if !key_counted => count.checked_mul(size).ok_or(Error::TooLarge)?,
            Some(_) => keys_total,
            None => {
                let ends: usize = EncodedEndList::END_SIZE
                    .checked_mul(count - 1)
                    .and_then(|ends: usize| ends.checked_add(ListRef::<K::Native>::COUNT_SIZE))
                    .ok_or(Error::TooLarge)?;
                check_struct_len(ends.checked_add(keys_total).ok_or(Error::TooLarge)?)?
            }
        }
    };
    let keys_end: usize = check_struct_len(
        keys_len
            .checked_add(MapRef::<K::Native, V::Native>::KEYS_END_SIZE)
            .ok_or(Error::TooLarge)?,
    )?;

    let values_len: usize = match val_size {
        Some(_) if V::Native::IS_BIT => count.div_ceil(8),
        Some(size) if !val_counted => count.checked_mul(size).ok_or(Error::TooLarge)?,
        Some(_) => vals_total,
        None => {
            let ends: usize = EncodedEndList::END_SIZE
                .checked_mul(count - 1)
                .ok_or(Error::TooLarge)?;
            check_struct_len(ends.checked_add(vals_total).ok_or(Error::TooLarge)?)?
        }
    };
    keys_end.checked_add(values_len).ok_or(Error::TooLarge)
}

/// Writes the map of the `keys` and the `values` at the `offset`. Returns the offset after it.
///
/// # Note
/// - The `values` are in the order of the `keys`.
/// - A map is the offset where its keys end, then its keys as a list and its values.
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
