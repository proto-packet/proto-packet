use crate::Error;
use crate::io::{
    Element, FIELD_LEVELS, Source, read_optional_tail_unchecked, read_tail_unchecked, set_encoded,
    set_tail_unchecked,
};

/// Encodes the `value` to a new vec.
///
/// # Errors
/// Returns an error if the `value` can't be encoded.
pub fn encode_to_vec<S>(value: &S) -> Result<Vec<u8>, Error>
where
    S: Source + ?Sized,
{
    let mut bytes: Vec<u8> = vec![0; value.source_len()?];
    unsafe { value.encode_source_unchecked(bytes.as_mut_slice()) };
    Ok(bytes)
}

/// Decodes a value of the type `T` from its encoded `bytes`.
///
/// # Errors
/// Returns an error if the `bytes` are not a valid `T`.
pub fn decode<T>(bytes: &[u8]) -> Result<T, Error>
where
    T: Element,
{
    T::validate_element(bytes)?;
    Ok(T::decode_element(unsafe {
        T::read_element_unchecked(bytes)
    }))
}

/// Reads the value of the fixed-size type `T` at the `offset`.
///
/// # Safety
/// The bytes at the `offset` must hold a valid value of the type.
#[inline]
pub unsafe fn read_value_unchecked<T>(bytes: &[u8], offset: usize) -> T::Ref<'_>
where
    T: Element,
{
    const { assert!(T::SIZE.is_some(), "the type must be of a fixed size") };

    let size: usize = T::SIZE.unwrap_or(0);
    unsafe { T::read_element_unchecked(bytes.get_unchecked(offset..offset + size)) }
}

/// Reads the value of the type `T` in the entry at the `index` of the tail of a variable-size struct.
///
/// # Note
/// - The `count` of ends of the struct are at the `ends` offset.
///
/// # Safety
/// The tail must be valid, the `index` must be at most the `count`, & the entry must be a valid `T`.
#[inline]
pub unsafe fn read_tail_value_unchecked<T>(
    bytes: &[u8],
    ends: usize,
    count: usize,
    index: usize,
) -> T::Ref<'_>
where
    T: Element,
{
    unsafe { T::read_element_unchecked(read_tail_unchecked(bytes, ends, count, index)) }
}

/// Reads the value of the type `T` in the entry at the `index` of the tail, or `None` if it is empty.
///
/// # Note
/// - The `count` of ends of the struct are at the `ends` offset.
///
/// # Safety
/// The tail must be valid, the `index` must be at most the `count`, & the entry must be a valid `T`.
#[inline]
pub unsafe fn read_optional_tail_value_unchecked<T>(
    bytes: &[u8],
    ends: usize,
    count: usize,
    index: usize,
) -> Option<T::Ref<'_>>
where
    T: Element,
{
    unsafe { read_optional_tail_unchecked(bytes, ends, count, index) }
        .map(|entry: &[u8]| unsafe { T::read_element_unchecked(entry) })
}

/// Gets the encoded length of the optional `value`, which is 0 when it is absent.
///
/// # Note
/// - An absent value in a tail is an empty entry.
///
/// # Errors
/// Returns an error if the `value` can't be encoded.
#[inline]
pub fn optional_value_len<S>(value: Option<&S>) -> Result<usize, Error>
where
    S: Source + ?Sized,
{
    match value {
        Some(value) => value.source_len(),
        None => Ok(0),
    }
}

/// Gets the encoded length of the optional `value`, with the `levels` that are left for it.
///
/// # Note
/// - An absent value in a tail is an empty entry, so its length is 0.
///
/// # Errors
/// Returns an error if the `value` can't be encoded, or if it needs more than the `levels`.
#[inline]
pub fn optional_value_len_nested<S>(value: Option<&S>, levels: usize) -> Result<usize, Error>
where
    S: Source + ?Sized,
{
    match value {
        Some(value) => value.source_len_nested(levels),
        None => Ok(0),
    }
}

/// Writes the `value` at the `offset`. Returns the offset after it.
///
/// # Safety
/// The length of the `value` is `Ok`, & the value at the `offset` is within the `bytes`.
#[inline]
pub unsafe fn write_value_unchecked<S>(value: &S, bytes: &mut [u8], offset: usize) -> usize
where
    S: Source + ?Sized,
{
    offset + unsafe { value.encode_source_unchecked(bytes.get_unchecked_mut(offset..)) }
}

/// Writes the optional `value` at the `offset`. Returns the offset after it.
///
/// # Note
/// - An absent value of a fixed-size type is zeros, & of a variable-size type is no bytes.
///
/// # Safety
/// The length of the `value` is `Ok`, & the value at the `offset` is within the `bytes`.
#[inline]
pub unsafe fn write_optional_value_unchecked<S>(
    value: Option<&S>,
    bytes: &mut [u8],
    offset: usize,
) -> usize
where
    S: Source + ?Sized,
{
    match value {
        Some(value) => unsafe { write_value_unchecked(value, bytes, offset) },
        None => {
            let size: usize = S::Native::SIZE.unwrap_or(0);
            unsafe { bytes.get_unchecked_mut(offset..offset + size) }.fill(0);
            offset + size
        }
    }
}

/// Sets the entry at the `index` of the tail of a variable-size struct to the `value`.
///
/// # Note
/// - The `count` of ends of the struct are at the `ends` offset.
/// - An absent `value` is an empty entry.
/// - The struct with the tail is one that nothing holds, so the `value` is a level below the first.
///
/// # Errors
/// - The `value` can't be encoded or needs too many levels.
/// - The struct would be more than `u32::MAX` bytes.
///
/// # Safety
/// - The tail must be valid, & the `index` must be at most the `count`.
/// - The `value` must be of the type of the field, & absent only when the field is optional.
pub unsafe fn set_tail_value_unchecked<S>(
    bytes: &mut Vec<u8>,
    ends: usize,
    count: usize,
    index: usize,
    value: Option<&S>,
) -> Result<(), Error>
where
    S: Source + ?Sized,
{
    let Some(value) = value else {
        return unsafe { set_tail_unchecked(bytes, ends, count, index, &[]) };
    };
    let len: usize = value.source_len_nested(FIELD_LEVELS)?;
    unsafe {
        set_encoded(value, len, |encoded: &[u8]| {
            set_tail_unchecked(bytes, ends, count, index, encoded)
        })
    }
}
