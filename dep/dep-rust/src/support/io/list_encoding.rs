use crate::Error;
use crate::io::{BitsetRef, Element, EncodedEndList, ListRef, Source};
use crate::support::{
    check_struct_len, encode_bits_unchecked, encode_end_unchecked, encode_u32_unchecked,
    is_within_levels,
};
use core::borrow::Borrow;

/// Gets the encoded length of the list of the `elements`, with the `levels` left for each.
///
/// # Note
/// - The `elements` are the sources `T` or borrows of them.
/// - The length of back-to-back elements is their count times their size.
/// - Bit elements are stored like a bitset.
/// - The levels of an element are only counted when the most levels of its type don't fit.
/// - An element whose levels are counted is gone through, also when its length is its size.
///
/// # Errors
/// - An element can't be encoded or needs more than the `levels`.
/// - A list of variable-size elements would be more than `u32::MAX` bytes.
pub(crate) fn elements_len_nested<T, I>(elements: I, levels: usize) -> Result<usize, Error>
where
    T: Source,
    I: ExactSizeIterator,
    I::Item: Borrow<T>,
{
    let count: usize = elements.len();
    if T::Native::IS_BIT {
        let len: usize = BitsetRef::encoded_len_of(count);
        return if len <= BitsetRef::MAX_BYTES {
            Ok(len)
        } else {
            Err(Error::TooLarge)
        };
    }
    let is_counted: bool = !is_within_levels(levels, T::Native::LEVELS);
    match ListRef::<T::Native>::PACKED_SIZE {
        Some(size) if !is_counted => count.checked_mul(size).ok_or(Error::TooLarge),
        Some(_) => sources_len::<T, I>(elements, levels, true),
        None if count == 0 => Ok(0),
        None => {
            let ends: usize = EncodedEndList::END_SIZE
                .checked_mul(count - 1)
                .and_then(|ends: usize| ends.checked_add(ListRef::<T::Native>::COUNT_SIZE))
                .ok_or(Error::TooLarge)?;
            let len: usize = sources_len::<T, I>(elements, levels, is_counted)?;
            check_struct_len(ends.checked_add(len).ok_or(Error::TooLarge)?)
        }
    }
}

/// Gets the encoded length of strictly increasing `elements`, with the `levels` left for each.
///
/// # Note
/// - Checks strict ascending order and sums lengths in a single pass.
///
/// # Errors
/// - Two consecutive elements are not strictly increasing.
/// - An element can't be encoded or needs more than the `levels`.
/// - A list of variable-size elements would be more than `u32::MAX` bytes.
pub(crate) fn ordered_elements_len_nested<T, I>(
    mut elements: I,
    levels: usize,
) -> Result<usize, Error>
where
    T: Source + Ord,
    I: ExactSizeIterator,
    I::Item: Borrow<T>,
{
    let count: usize = elements.len();
    let Some(mut previous) = elements.next() else {
        return Ok(0);
    };
    let is_counted: bool = !is_within_levels(levels, T::Native::LEVELS);
    let packed: Option<usize> = ListRef::<T::Native>::PACKED_SIZE;
    let measure_each: bool = !T::Native::IS_BIT && (packed.is_none() || is_counted);
    let measure = |element: &T| -> Result<usize, Error> {
        if is_counted {
            element.source_len_nested(levels)
        } else {
            element.source_len()
        }
    };
    let mut total: usize = if measure_each {
        measure(previous.borrow())?
    } else {
        0
    };
    for element in elements {
        if !(previous.borrow() < element.borrow()) {
            return Err(Error::InvalidSet);
        }
        if measure_each {
            total = total
                .checked_add(measure(element.borrow())?)
                .ok_or(Error::TooLarge)?;
        }
        previous = element;
    }
    if T::Native::IS_BIT {
        let len: usize = BitsetRef::encoded_len_of(count);
        return if len <= BitsetRef::MAX_BYTES {
            Ok(len)
        } else {
            Err(Error::TooLarge)
        };
    }
    match packed {
        Some(size) if !is_counted => count.checked_mul(size).ok_or(Error::TooLarge),
        Some(_) => Ok(total),
        None => {
            let ends: usize = EncodedEndList::END_SIZE
                .checked_mul(count - 1)
                .and_then(|ends: usize| ends.checked_add(ListRef::<T::Native>::COUNT_SIZE))
                .ok_or(Error::TooLarge)?;
            check_struct_len(ends.checked_add(total).ok_or(Error::TooLarge)?)
        }
    }
}

/// Gets the sum of the lengths of the `elements`, which have the `levels` left when `is_counted`.
///
/// # Errors
/// Returns an error if an element can't be encoded or needs more than the `levels`.
pub(crate) fn sources_len<T, I>(
    elements: I,
    levels: usize,
    is_counted: bool,
) -> Result<usize, Error>
where
    T: Source,
    I: Iterator,
    I::Item: Borrow<T>,
{
    let mut len: usize = 0;
    for element in elements {
        let element: &T = element.borrow();
        let element_len: usize = if is_counted {
            element.source_len_nested(levels)?
        } else {
            element.source_len()?
        };
        len = len.checked_add(element_len).ok_or(Error::TooLarge)?;
    }
    Ok(len)
}

/// Writes the list of the `sources` at the `offset`. Returns the offset after it.
///
/// # Note
/// - Back-to-back sources are written together. (see [Source::encode_sources_unchecked])
///
/// # Safety
/// The encoding of the list must be within the `bytes`.
/// The length of the encoding must be one that [elements_len_nested] gives.
pub(crate) unsafe fn encode_slice_unchecked<S>(
    sources: &[S],
    bytes: &mut [u8],
    offset: usize,
) -> usize
where
    S: Source,
{
    if ListRef::<S::Native>::PACKED_SIZE.is_some() {
        let target: &mut [u8] = unsafe { bytes.get_unchecked_mut(offset..) };
        offset + unsafe { S::encode_sources_unchecked(sources, target) }
    } else {
        unsafe { encode_sources_unchecked::<S, _>(sources.iter(), bytes, offset) }
    }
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
/// - A value of `T` is as large as its encoding and has no padding.
/// - On a little-endian target the bytes of a value of `T` in memory are its encoding.
pub unsafe fn encode_plain_elements_unchecked<T>(elements: &[T], target: &mut [u8]) -> usize
where
    T: Element + Copy,
{
    let len: usize = core::mem::size_of_val(elements);
    debug_assert!(T::SIZE == Some(core::mem::size_of::<T>()));
    debug_assert!(len <= target.len());

    if cfg!(target_endian = "little") {
        unsafe {
            core::ptr::copy_nonoverlapping(
                elements.as_ptr().cast::<u8>(),
                target.as_mut_ptr(),
                len,
            );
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
/// - Fixed-size elements are back to back.
/// - Bit elements are stored like a bitset.
/// - Variable-size elements follow their count and their [EndList](crate::io::EncodedEndList).
/// - Elements of no size are written like variable-size elements.
///
/// # Safety
/// The encoding of the list must be within the `bytes`.
/// The length of the encoding must be one that [elements_len_nested] gives.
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
    if T::Native::IS_BIT {
        unsafe { encode_bits_unchecked(elements, bytes, offset) };
        return unsafe { BitsetRef::encode_marker_unchecked(count, bytes, offset) };
    }
    let is_packed: bool = ListRef::<T::Native>::PACKED_SIZE.is_some();
    let ends: usize = offset + ListRef::<T::Native>::COUNT_SIZE;
    let mut end: usize = offset;
    if !is_packed {
        unsafe { encode_u32_unchecked(count as u32, bytes, offset) };
        end = ends + EncodedEndList::END_SIZE * (count - 1);
    }
    for (index, element) in elements.enumerate() {
        let target: &mut [u8] = unsafe { bytes.get_unchecked_mut(end..) };
        end += unsafe { element.borrow().encode_source_unchecked(target) };
        if !is_packed && index + 1 < count {
            let end_offset: usize = ends + EncodedEndList::END_SIZE * index;
            unsafe { encode_end_unchecked(end - ends, bytes, end_offset) };
        }
    }
    end
}
