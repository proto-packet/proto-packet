use crate::DecodeError;
use crate::io::{
    EncodedEndList, decode_u16_unchecked, decode_u32_unchecked, decode_u64_unchecked,
    read_tail_unchecked,
};
use crate::types::{Float32, Float64};

/// The most levels a value nests, counting itself.
///
/// # Note
/// - A struct, a message & a variant is each a level, & a value in it is a level below it.
/// - A list, an array & a map isn't a level, so its elements are at the level of what holds it.
pub const MAX_NESTED_LEVELS: usize = 64;

/// The levels that are left for a value in a struct or a message that nothing holds.
pub(crate) const FIELD_LEVELS: usize = MAX_NESTED_LEVELS - 1;

/// Checks a value of the `depth` fits in the `levels` that are left for it.
///
/// # Errors
/// Returns an error if the `depth` is more than the `levels`.
#[inline]
pub const fn check_nested_levels(levels: usize, depth: usize) -> Result<(), DecodeError> {
    if depth > levels {
        Err(DecodeError::NestedTooDeep)
    } else {
        Ok(())
    }
}

/// Checks if every value of a type with the `most` levels fits in the `levels` left for it.
///
/// # Note
/// - The levels of a value that fits don't need to be counted.
/// - A type whose values have no most levels has `None`.
#[inline]
#[must_use]
pub(crate) const fn is_within_levels(levels: usize, most: Option<usize>) -> bool {
    matches!(most, Some(most) if most <= levels)
}

/// Gets the most levels of a value that holds values with the `a` & the `b` most levels.
///
/// # Note
/// - The value isn't a level itself. (ex: a map with its keys & its values)
#[must_use]
pub(crate) const fn most_levels(a: Option<usize>, b: Option<usize>) -> Option<usize> {
    match (a, b) {
        (Some(a), Some(b)) => Some(if a > b { a } else { b }),
        _ => None,
    }
}

/// Checks the `bytes` can hold a value of the `size`.
///
/// # Errors
/// Returns an error if the `bytes` are shorter than the `size`.
#[inline]
pub const fn check_len(bytes: &[u8], size: usize) -> Result<(), DecodeError> {
    if bytes.len() < size {
        return Err(DecodeError::TooShort {
            expected: size,
            actual: bytes.len(),
        });
    }
    Ok(())
}

/// Checks the `bytes` are exactly the `size` of a fixed-size value.
///
/// # Errors
/// Returns an error if the `bytes` are shorter or longer than the `size`.
#[inline]
pub const fn check_exact_len(bytes: &[u8], size: usize) -> Result<(), DecodeError> {
    if bytes.len() > size {
        return Err(DecodeError::TooLong {
            expected: size,
            actual: bytes.len(),
        });
    }
    check_len(bytes, size)
}

/// Checks the bits of the `byte` from the `used` count of bits up are 0.
///
/// # Errors
/// Returns an error if an unused bit is not 0.
#[inline]
pub const fn check_unused_bits(byte: u8, used: u8) -> Result<(), DecodeError> {
    if byte >> used == 0 {
        Ok(())
    } else {
        Err(DecodeError::InvalidBitPadding)
    }
}

/// Checks the tail of a variable-size struct, whose `count` of ends are at the `ends` offset.
///
/// # Errors
/// - The `bytes` are shorter than the end list or longer than `u32::MAX`.
/// - An end is before the end list ends or before the end ahead of it.
/// - An end is past the `bytes`.
#[inline]
pub fn check_tail(bytes: &[u8], ends: usize, count: usize) -> Result<(), DecodeError> {
    check_len(bytes, ends + EncodedEndList::END_SIZE * count)?;
    EncodedEndList::validate(unsafe { bytes.get_unchecked(ends..) }, count + 1)
}

/// Checks the `bytes` are a string.
///
/// # Note
/// - The `bytes` are tested for ASCII first.
/// - The ASCII test is much faster than the UTF-8 check for a short string.
/// - Most strings are short.
///
/// # Errors
/// Returns an error if the `bytes` are not valid UTF-8.
#[inline]
pub const fn check_utf8(bytes: &[u8]) -> Result<(), DecodeError> {
    if bytes.is_ascii() {
        return Ok(());
    }
    match std::str::from_utf8(bytes) {
        Ok(_) => Ok(()),
        Err(_) => Err(DecodeError::InvalidUtf8),
    }
}

/// Checks the `bool` byte at the `offset` is 0 or 1.
///
/// # Errors
/// Returns an error if the byte is not within the `bytes`, or if it is more than 1.
#[inline]
pub const fn check_bool(bytes: &[u8], offset: usize) -> Result<(), DecodeError> {
    if let Err(error) = check_len(bytes, offset + 1) {
        return Err(error);
    }
    if bytes[offset] <= 1 {
        Ok(())
    } else {
        Err(DecodeError::InvalidBool)
    }
}

/// Checks the enum at the `offset` is a tag number, which is never 0.
///
/// # Errors
/// Returns an error if the value is not within the `bytes`, or if it is 0.
#[inline]
pub fn check_enum(bytes: &[u8], offset: usize) -> Result<(), DecodeError> {
    check_len(bytes, offset + 2)?;
    if unsafe { decode_u16_unchecked(bytes, offset) } == 0 {
        Err(DecodeError::InvalidEnum)
    } else {
        Ok(())
    }
}

/// Checks the `char` at the `offset` is a Unicode scalar value.
///
/// # Errors
/// - The value is not within the `bytes`.
/// - The value is more than `0x10FFFF`, or is a surrogate.
#[inline]
pub fn check_char(bytes: &[u8], offset: usize) -> Result<(), DecodeError> {
    check_len(bytes, offset + 4)?;
    let value: u32 = unsafe { decode_u32_unchecked(bytes, offset) };
    if char::from_u32(value).is_some() {
        Ok(())
    } else {
        Err(DecodeError::InvalidChar)
    }
}

/// Checks the `f32` at the `offset` is a value.
///
/// # Errors
/// - The value is not within the `bytes`.
/// - The value is `-0.0`, or is a NaN with the wrong bits.
#[inline]
pub fn check_f32(bytes: &[u8], offset: usize) -> Result<(), DecodeError> {
    check_len(bytes, offset + 4)?;
    if Float32::is_valid_bits(unsafe { decode_u32_unchecked(bytes, offset) }) {
        Ok(())
    } else {
        Err(DecodeError::InvalidFloat)
    }
}

/// Checks the `f64` at the `offset` is a value.
///
/// # Errors
/// - The value is not within the `bytes`.
/// - The value is `-0.0`, or is a NaN with the wrong bits.
#[inline]
pub fn check_f64(bytes: &[u8], offset: usize) -> Result<(), DecodeError> {
    check_len(bytes, offset + 8)?;
    if Float64::is_valid_bits(unsafe { decode_u64_unchecked(bytes, offset) }) {
        Ok(())
    } else {
        Err(DecodeError::InvalidFloat)
    }
}

/// Checks the `size` of bytes at the `offset` of an absent field are zeros.
///
/// # Errors
/// Returns an error if the bytes are not within the `bytes`, or if a byte is not 0.
#[inline]
pub fn check_absent(bytes: &[u8], offset: usize, size: usize) -> Result<(), DecodeError> {
    check_len(bytes, offset + size)?;
    if bytes[offset..offset + size]
        .iter()
        .all(|byte: &u8| *byte == 0)
    {
        Ok(())
    } else {
        Err(DecodeError::InvalidOptional)
    }
}

/// Checks the `bit` of the byte at the `offset` of an absent `bool` field is 0.
///
/// # Errors
/// Returns an error if the byte is not within the `bytes`, or if the bit is 1.
#[inline]
pub const fn check_absent_bit(bytes: &[u8], offset: usize, bit: u8) -> Result<(), DecodeError> {
    debug_assert!(bit < 8);

    if let Err(error) = check_len(bytes, offset + 1) {
        return Err(error);
    }
    if bytes[offset] & (1 << bit) == 0 {
        Ok(())
    } else {
        Err(DecodeError::InvalidOptional)
    }
}

/// Checks the entry at the `index` of the tail of an absent field is empty.
///
/// # Note
/// - The `count` of ends of the variable-size struct are at the `ends` offset.
/// - The tail must be checked first.
///
/// # Errors
/// Returns an error if the entry is not empty.
#[inline]
pub fn check_tail_absent(
    bytes: &[u8],
    ends: usize,
    count: usize,
    index: usize,
) -> Result<(), DecodeError> {
    debug_assert!(index <= count);

    if unsafe { read_tail_unchecked(bytes, ends, count, index) }.is_empty() {
        Ok(())
    } else {
        Err(DecodeError::InvalidOptional)
    }
}

/// Checks the `len` of a variable-size struct. Returns the `len`.
///
/// # Errors
/// Returns an error if the `len` is more than `u32::MAX`.
#[inline]
pub const fn check_struct_len(len: usize) -> Result<usize, DecodeError> {
    if len > u32::MAX as usize {
        Err(DecodeError::TooLarge)
    } else {
        Ok(len)
    }
}

/// Checks the `lens` of the header & of the tail entries of a variable-size struct. Returns their sum.
///
/// # Note
/// - The sum can't wrap, since a list of zero-size elements can have a length but no bytes.
///
/// # Errors
/// Returns an error if the sum is more than `u32::MAX`.
#[inline]
pub fn check_struct_lens<const N: usize>(lens: [usize; N]) -> Result<usize, DecodeError> {
    check_struct_len(lens.into_iter().fold(0, usize::saturating_add))
}
