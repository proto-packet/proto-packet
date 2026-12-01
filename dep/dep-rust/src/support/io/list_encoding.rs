use crate::Error;
use crate::build::List;
use crate::io::{Element, MAX_NESTED_LEVELS, Source};
use crate::support::{encode_end_unchecked, is_within_levels};
use std::borrow::Borrow;

/// Gets the encoded length of the `list`.
///
/// # Note
/// - A slice of the sources of the elements is a [List].
///
/// # Errors
/// - An element can't be encoded.
/// - A list of variable-size elements would be more than `u32::MAX` bytes.
#[inline]
pub(crate) fn list_len<'l, S, L>(list: L) -> Result<usize, Error>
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
pub(crate) fn list_len_nested<'l, S, L>(list: L, levels: usize) -> Result<usize, Error>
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
    match T::Native::SIZE {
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
pub(crate) fn elements_len<T, I>(elements: I) -> Result<usize, Error>
where
    T: Source,
    I: ExactSizeIterator,
    I::Item: Borrow<T>,
{
    let count: usize = elements.len();
    match packed_size::<T>() {
        Some(_) if !is_within_levels(MAX_NESTED_LEVELS, T::Native::LEVELS) => {
            elements_len_nested::<T, I>(elements, MAX_NESTED_LEVELS)
        }
        Some(size) => count.checked_mul(size).ok_or(Error::TooLarge),
        None if count == 0 => Ok(0),
        None => {
            let mut len: usize = count.checked_mul(4).ok_or(Error::TooLarge)?;
            for element in elements {
                len = len
                    .checked_add(element.borrow().source_len()?)
                    .ok_or(Error::TooLarge)?;
            }
            if len > u32::MAX as usize {
                Err(Error::TooLarge)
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
pub(crate) fn elements_len_nested<T, I>(elements: I, levels: usize) -> Result<usize, Error>
where
    T: Source,
    I: ExactSizeIterator,
    I::Item: Borrow<T>,
{
    if is_within_levels(levels, T::Native::LEVELS) {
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
        count.checked_mul(4).ok_or(Error::TooLarge)?
    };
    for element in elements {
        len = len
            .checked_add(element.borrow().source_len_nested(levels)?)
            .ok_or(Error::TooLarge)?;
    }
    if !is_packed && len > u32::MAX as usize {
        Err(Error::TooLarge)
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
pub(crate) unsafe fn encode_list_unchecked<'l, S, L>(
    list: L,
    bytes: &mut [u8],
    offset: usize,
) -> usize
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
            end += unsafe { element.encode_source_unchecked(target) };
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
pub(crate) unsafe fn encode_sources_unchecked<T, I>(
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
