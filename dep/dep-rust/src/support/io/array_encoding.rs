use crate::Error;
use crate::io::{Element, EncodedEndList, Source};
use crate::support::{check_struct_len, encode_end_unchecked, is_within_levels, sources_len};
use core::borrow::Borrow;

/// Gets the encoded length of the `elements` of an array, with the `levels` left for each.
///
/// # Note
/// - The `elements` are stored without their count, since the length is part of the type.
/// - The length of fixed-size elements is their count times their size.
/// - The levels of an element are only counted when the most levels of its type don't fit.
/// - An element whose levels are counted is gone through, also when its length is its size.
/// - An element that is a bit has no levels, so its levels always fit.
///
/// # Errors
/// - An element can't be encoded or needs more than the `levels`.
/// - An array of variable-size elements would be more than `u32::MAX` bytes.
pub(crate) fn array_elements_len_nested<T, I>(elements: I, levels: usize) -> Result<usize, Error>
where
    T: Source,
    I: ExactSizeIterator,
    I::Item: Borrow<T>,
{
    let count: usize = elements.len();
    let is_counted: bool = !is_within_levels(levels, T::Native::LEVELS);
    match T::Native::SIZE {
        Some(_) if T::Native::IS_BIT => Ok(count.div_ceil(8)),
        Some(size) if !is_counted => count.checked_mul(size).ok_or(Error::TooLarge),
        Some(_) => sources_len::<T, I>(elements, levels, true),
        None => {
            let ends: usize = EncodedEndList::END_SIZE
                .checked_mul(count.saturating_sub(1))
                .ok_or(Error::TooLarge)?;
            let len: usize = sources_len::<T, I>(elements, levels, is_counted)?;
            check_struct_len(ends.checked_add(len).ok_or(Error::TooLarge)?)
        }
    }
}

/// Writes the `elements` at the `offset`, without their count. Returns the offset after them.
///
/// # Safety
/// The encoding of the `elements` must be within the `bytes`.
/// The length of the encoding must be one that [array_elements_len_nested] gives.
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

/// Writes the bit `elements` at the `offset`. Returns the offset after them.
///
/// # Note
/// - An element is a bit that is set when the byte it is on its own isn't 0.
/// - The bits after the last element are written as 0.
///
/// # Safety
/// The encoding of the `elements` must be within the `bytes`.
pub(crate) unsafe fn encode_bits_unchecked<T, I>(
    mut elements: I,
    bytes: &mut [u8],
    offset: usize,
) -> usize
where
    T: Source,
    I: ExactSizeIterator,
    I::Item: Borrow<T>,
{
    let end: usize = offset + elements.len().div_ceil(8);
    let target: &mut [u8] = unsafe { bytes.get_unchecked_mut(offset..end) };
    for slot in target {
        let mut packed: u8 = 0;
        for bit in 0..8 {
            let Some(element) = elements.next() else {
                break;
            };
            let mut byte: [u8; 1] = [0];
            unsafe {
                element
                    .borrow()
                    .encode_source_unchecked(byte.as_mut_slice())
            };
            packed |= u8::from(byte[0] != 0) << bit;
        }
        *slot = packed;
    }
    end
}
