use crate::Error;
use crate::io::{Element, EncodedEndList, MAX_NESTED_LEVELS, Source};
use crate::support::{encode_end_unchecked, is_within_levels};
use std::borrow::Borrow;

/// Gets the encoded length of the `array`, which is 0 if it is absent.
///
/// # Errors
/// - An element can't be encoded.
/// - An array of variable-size elements would be more than `u32::MAX` bytes.
pub(crate) fn array_len<T, const N: usize>(array: Option<&[T; N]>) -> Result<usize, Error>
where
    T: Source,
{
    match array {
        Some(array) => array_elements_len::<T, _>(array.iter()),
        None => Ok(0),
    }
}

/// Gets the encoded length of the `array`, with the `levels` that are left for each element.
///
/// # Note
/// - The length of an absent `array` is 0.
/// - An array isn't a level, so its elements have the `levels` of what holds it.
/// - The length of an array of fixed-size elements is its size.
/// - The length of a fixed-size array is only gotten here for its levels.
///
/// # Errors
/// - An element can't be encoded or needs more than the `levels`.
/// - An array of variable-size elements would be more than `u32::MAX` bytes.
pub(crate) fn array_len_nested<T, const N: usize>(
    array: Option<&[T; N]>,
    levels: usize,
) -> Result<usize, Error>
where
    T: Source,
{
    match array {
        Some(array) => array_elements_len_nested::<T, _>(array.iter(), levels),
        None => Ok(0),
    }
}

/// Gets the encoded length of the `elements`, with the `levels` that are left for each.
///
/// # Note
/// - The `elements` are stored without their count.
/// - The levels of an element are only counted when the most levels of its type don't fit.
/// - An element whose levels are counted is gone through, also when its length is its size.
/// - An element that is a bit has no levels, so its levels always fit.
pub(crate) fn array_elements_len_nested<T, I>(elements: I, levels: usize) -> Result<usize, Error>
where
    T: Source,
    I: ExactSizeIterator,
    I::Item: Borrow<T>,
{
    if is_within_levels(levels, T::Native::LEVELS) {
        return array_elements_len(elements);
    }
    debug_assert!(!T::Native::IS_BIT);

    let is_fixed_size: bool = T::Native::SIZE.is_some();
    let mut len: usize = if is_fixed_size {
        0
    } else {
        EncodedEndList::END_SIZE
            .checked_mul(elements.len().saturating_sub(1))
            .ok_or(Error::TooLarge)?
    };
    for element in elements {
        len = len
            .checked_add(element.borrow().source_len_nested(levels)?)
            .ok_or(Error::TooLarge)?;
    }
    if !is_fixed_size && len > u32::MAX as usize {
        Err(Error::TooLarge)
    } else {
        Ok(len)
    }
}

/// Writes the `array` at the `offset`, or nothing if it is absent. Returns the offset after it.
///
/// # Note
/// - Fixed-size elements are back to back.
/// - `bool` elements are bits, 8 to a byte from its least significant bit.
/// - Variable-size elements follow their [EndList](crate::io::EncodedEndList).
/// - An array has no count, since its length is part of its type.
///
/// # Safety
/// The encoding of the `array` must be within the `bytes`.
/// The length of the encoding must be one that [array_len] gives.
pub(crate) unsafe fn encode_tail_array_unchecked<T, const N: usize>(
    array: Option<&[T; N]>,
    bytes: &mut [u8],
    offset: usize,
) -> usize
where
    T: Source,
{
    match array {
        Some(array) => unsafe {
            encode_array_elements_unchecked::<T, _>(array.iter(), bytes, offset)
        },
        None => offset,
    }
}

/// Writes the `elements` at the `offset`, without their count. Returns the offset after them.
///
/// # Safety
/// The encoding of the `elements` must be within the `bytes`.
/// The length of the encoding must be one that [array_elements_len] gives.
pub(crate) unsafe fn encode_array_elements_unchecked<T, I>(
    elements: I,
    bytes: &mut [u8],
    offset: usize,
) -> usize
where
    T: Source,
    I: ExactSizeIterator,
    I::Item: Borrow<T>,
{
    if T::Native::IS_BIT {
        return unsafe { encode_bits_unchecked(elements, bytes, offset) };
    }
    let count: usize = elements.len();
    let is_fixed_size: bool = T::Native::SIZE.is_some();
    let mut end: usize = offset;
    if !is_fixed_size {
        end += EncodedEndList::END_SIZE * count.saturating_sub(1);
    }
    for (index, element) in elements.enumerate() {
        let target: &mut [u8] = unsafe { bytes.get_unchecked_mut(end..) };
        end += unsafe { element.borrow().encode_source_unchecked(target) };
        if !is_fixed_size && index + 1 < count {
            let end_offset: usize = offset + EncodedEndList::END_SIZE * index;
            unsafe { encode_end_unchecked(end - offset, bytes, end_offset) };
        }
    }
    end
}

/// Gets the encoded length of the `elements`, with every level left for each.
///
/// # Note
/// - The `elements` are stored without their count.
/// - The length of fixed-size elements is their count times their size.
/// - Fixed-size elements are only gone through for a type with more levels than a value nests.
fn array_elements_len<T, I>(elements: I) -> Result<usize, Error>
where
    T: Source,
    I: ExactSizeIterator,
    I::Item: Borrow<T>,
{
    let count: usize = elements.len();
    match T::Native::SIZE {
        Some(_) if T::Native::IS_BIT => Ok(count.div_ceil(8)),
        Some(_) if !is_within_levels(MAX_NESTED_LEVELS, T::Native::LEVELS) => {
            array_elements_len_nested(elements, MAX_NESTED_LEVELS)
        }
        Some(size) => count.checked_mul(size).ok_or(Error::TooLarge),
        None => {
            let mut len: usize = EncodedEndList::END_SIZE
                .checked_mul(count.saturating_sub(1))
                .ok_or(Error::TooLarge)?;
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

/// Writes the bit `elements` at the `offset`. Returns the offset after them.
///
/// # Note
/// - An element is a bit that is set when the byte it is in a list isn't 0.
/// - The bits after the last element are written as 0.
///
/// # Safety
/// The encoding of the `elements` must be within the `bytes`.
unsafe fn encode_bits_unchecked<T, I>(elements: I, bytes: &mut [u8], offset: usize) -> usize
where
    T: Source,
    I: ExactSizeIterator,
    I::Item: Borrow<T>,
{
    let end: usize = offset + elements.len().div_ceil(8);
    let target: &mut [u8] = unsafe { bytes.get_unchecked_mut(offset..end) };
    target.fill(0);
    for (index, element) in elements.enumerate() {
        let mut byte: [u8; 1] = [0];
        unsafe {
            element
                .borrow()
                .encode_source_unchecked(byte.as_mut_slice())
        };
        if byte[0] != 0 {
            target[index / 8] |= 1 << (index % 8);
        }
    }
    end
}
