use crate::Error;
use crate::support::{decode_u16_unchecked, decode_u32_unchecked, decode_u64_unchecked};
use crate::types::{Float32, Float64, TimeOfDay};

/// Checks the `bytes` can hold a value of the `size`.
///
/// # Errors
/// Returns an error if the `bytes` are shorter than the `size`.
#[inline]
pub const fn check_len(bytes: &[u8], size: usize) -> Result<(), Error> {
    if bytes.len() < size {
        return Err(Error::TooShort {
            expected: size,
            actual: bytes.len(),
        });
    }
    Ok(())
}

/// Checks the `bytes` hold a value of the `size` at the `offset`.
///
/// # Note
/// - The end of the value is never added up, so a huge `offset` can't wrap.
///
/// # Errors
/// Returns an error if the `bytes` are shorter than the `offset` & the `size`.
#[inline]
pub(crate) const fn check_len_at(bytes: &[u8], offset: usize, size: usize) -> Result<(), Error> {
    if bytes.len() < offset || bytes.len() - offset < size {
        return Err(Error::TooShort {
            expected: offset.saturating_add(size),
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
pub const fn check_exact_len(bytes: &[u8], size: usize) -> Result<(), Error> {
    if bytes.len() > size {
        return Err(Error::TooLong {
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
pub const fn check_unused_bits(byte: u8, used: u8) -> Result<(), Error> {
    debug_assert!(used < 8);

    if byte >> used == 0 {
        Ok(())
    } else {
        Err(Error::InvalidBitPadding)
    }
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
#[inline(always)]
pub const fn check_utf8(bytes: &[u8]) -> Result<(), Error> {
    if bytes.len() <= 32 && is_short_ascii(bytes) {
        Ok(())
    } else {
        check_long_utf8(bytes)
    }
}

/// Checks the `bytes` of a string that is long or not ASCII are a string.
///
/// # Errors
/// Returns an error if the `bytes` are not valid UTF-8.
#[inline(never)]
const fn check_long_utf8(bytes: &[u8]) -> Result<(), Error> {
    if bytes.is_ascii() {
        return Ok(());
    }
    match std::str::from_utf8(bytes) {
        Ok(_) => Ok(()),
        Err(_) => Err(Error::InvalidUtf8),
    }
}

/// Tests the `bytes` of a string of at most 32 bytes for ASCII.
///
/// # Note
/// - The loads overlap, so a length only picks one of 4 ways.
/// - A loop over the bytes mispredicts its end when the lengths of the strings vary.
#[inline(always)]
const fn is_short_ascii(bytes: &[u8]) -> bool {
    debug_assert!(bytes.len() <= 32);

    let len: usize = bytes.len();
    let ptr: *const u8 = bytes.as_ptr();
    unsafe {
        if len >= 8 {
            let middle: usize = if len < 16 { len - 8 } else { 8 };
            let late: usize = len.saturating_sub(16);
            let bits: u64 = ptr.cast::<u64>().read_unaligned()
                | ptr.add(middle).cast::<u64>().read_unaligned()
                | ptr.add(late).cast::<u64>().read_unaligned()
                | ptr.add(len - 8).cast::<u64>().read_unaligned();
            bits & 0x8080_8080_8080_8080 == 0
        } else if len >= 4 {
            let bits: u32 = ptr.cast::<u32>().read_unaligned()
                | ptr.add(len - 4).cast::<u32>().read_unaligned();
            bits & 0x8080_8080 == 0
        } else if len > 0 {
            (*ptr | *ptr.add(len / 2) | *ptr.add(len - 1)) & 0x80 == 0
        } else {
            true
        }
    }
}

/// Checks the `bool` byte at the `offset` is 0 or 1.
///
/// # Errors
/// Returns an error if the byte is not within the `bytes`, or if it is more than 1.
#[inline]
pub(crate) const fn check_bool(bytes: &[u8], offset: usize) -> Result<(), Error> {
    if let Err(error) = check_len_at(bytes, offset, 1) {
        return Err(error);
    }
    if bytes[offset] <= 1 {
        Ok(())
    } else {
        Err(Error::InvalidBool)
    }
}

/// Checks the enum at the `offset` is a tag number, which is never 0.
///
/// # Errors
/// Returns an error if the value is not within the `bytes`, or if it is 0.
#[inline]
pub fn check_enum(bytes: &[u8], offset: usize) -> Result<(), Error> {
    check_len_at(bytes, offset, 2)?;
    if unsafe { decode_u16_unchecked(bytes, offset) } == 0 {
        Err(Error::InvalidEnum)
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
pub fn check_char(bytes: &[u8], offset: usize) -> Result<(), Error> {
    check_len_at(bytes, offset, 4)?;
    let value: u32 = unsafe { decode_u32_unchecked(bytes, offset) };
    if char::from_u32(value).is_some() {
        Ok(())
    } else {
        Err(Error::InvalidChar)
    }
}

/// Checks the `timeofday` at the `offset` is less than a day.
///
/// # Errors
/// - The value is not within the `bytes`.
/// - The value is a day or more.
#[inline]
pub fn check_time_of_day(bytes: &[u8], offset: usize) -> Result<(), Error> {
    check_len_at(bytes, offset, 8)?;
    if unsafe { decode_u64_unchecked(bytes, offset) } < TimeOfDay::DAY {
        Ok(())
    } else {
        Err(Error::InvalidTimeOfDay)
    }
}

/// Checks the `f32` at the `offset` is a value.
///
/// # Errors
/// - The value is not within the `bytes`.
/// - The value is `-0.0`, or is a NaN with the wrong bits.
#[inline]
pub fn check_f32(bytes: &[u8], offset: usize) -> Result<(), Error> {
    check_len_at(bytes, offset, 4)?;
    if Float32::is_valid_bits(unsafe { decode_u32_unchecked(bytes, offset) }) {
        Ok(())
    } else {
        Err(Error::InvalidFloat)
    }
}

/// Checks the `f64` at the `offset` is a value.
///
/// # Errors
/// - The value is not within the `bytes`.
/// - The value is `-0.0`, or is a NaN with the wrong bits.
#[inline]
pub fn check_f64(bytes: &[u8], offset: usize) -> Result<(), Error> {
    check_len_at(bytes, offset, 8)?;
    if Float64::is_valid_bits(unsafe { decode_u64_unchecked(bytes, offset) }) {
        Ok(())
    } else {
        Err(Error::InvalidFloat)
    }
}

/// Checks the `size` of bytes at the `offset` of an absent field are zeros.
///
/// # Errors
/// Returns an error if the bytes are not within the `bytes`, or if a byte is not 0.
#[inline]
pub fn check_absent(bytes: &[u8], offset: usize, size: usize) -> Result<(), Error> {
    check_len_at(bytes, offset, size)?;
    if bytes[offset..offset + size]
        .iter()
        .all(|byte: &u8| *byte == 0)
    {
        Ok(())
    } else {
        Err(Error::InvalidOptional)
    }
}

/// Checks the `bit` of the byte at the `offset` of an absent `bool` field is 0.
///
/// # Errors
/// Returns an error if the byte is not within the `bytes`, or if the bit is 1.
#[inline]
pub const fn check_absent_bit(bytes: &[u8], offset: usize, bit: u8) -> Result<(), Error> {
    debug_assert!(bit < 8);

    if let Err(error) = check_len_at(bytes, offset, 1) {
        return Err(error);
    }
    if bytes[offset] & (1 << bit) == 0 {
        Ok(())
    } else {
        Err(Error::InvalidOptional)
    }
}

/// Checks the `len` of a variable-size struct. Returns the `len`.
///
/// # Errors
/// Returns an error if the `len` is more than `u32::MAX`.
#[inline]
pub(crate) const fn check_struct_len(len: usize) -> Result<usize, Error> {
    if len > u32::MAX as usize {
        Err(Error::TooLarge)
    } else {
        Ok(len)
    }
}

/// Checks the `lens` of the header & of the tail entries of a variable-size struct. Returns their sum.
///
/// # Note
/// - A length isn't bounded by memory, so the sum is checked. (ex: a list of zero-size elements)
///
/// # Errors
/// Returns an error if the sum is more than `u32::MAX`.
#[inline]
pub fn check_struct_lens<const N: usize>(lens: [usize; N]) -> Result<usize, Error> {
    let len: usize = lens
        .into_iter()
        .try_fold(0, usize::checked_add)
        .ok_or(Error::TooLarge)?;
    check_struct_len(len)
}
