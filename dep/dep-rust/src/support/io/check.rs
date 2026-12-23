use crate::Error;
use crate::io::Element;
use crate::support::{
    decode_u16_unchecked, decode_u32_unchecked, decode_u64_unchecked, decode_u128_unchecked,
};
use crate::types::{Float16, Float32, Float64, Float128, TimeOfDay};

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
/// Returns an error if the `bytes` are shorter than the `offset` and the `size`.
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
    if bytes.len() <= 32 {
        return check_short_utf8(bytes);
    }
    let is_utf8: bool = bytes.is_ascii() || core::str::from_utf8(bytes).is_ok();
    if is_utf8 {
        Ok(())
    } else {
        Err(Error::InvalidUtf8)
    }
}

/// Checks the `bytes` of a string of at most 32 bytes that isn't ASCII are a string.
///
/// # Errors
/// Returns an error if the `bytes` are not valid UTF-8.
#[inline(never)]
const fn check_short_utf8(bytes: &[u8]) -> Result<(), Error> {
    if is_short_utf8(bytes) {
        Ok(())
    } else {
        Err(Error::InvalidUtf8)
    }
}

/// Tests the `bytes` of a string of at most 32 bytes for UTF-8.
///
/// # Note
/// - The bytes are copied into 32 bytes of zeros, and an automaton takes all 32.
/// - So the test has no branch on the length or on the characters.
/// - A zero after a character that isn't done ends in the reject state, so the end is checked.
/// - A loop over the characters mispredicts on their sizes and on its end.
#[inline(always)]
const fn is_short_utf8(bytes: &[u8]) -> bool {
    debug_assert!(bytes.len() <= 32);

    let padded: [u8; 32] = copy_short(bytes);
    let mut state: u64 = Utf8::ACCEPT;
    let mut index: usize = 0;
    while index < padded.len() {
        state = Utf8::ROWS[padded[index] as usize] >> (state & Utf8::STATE_MASK);
        index += 1;
    }
    state & Utf8::STATE_MASK == Utf8::ACCEPT
}

/// Copies the `bytes` of a string of at most 32 bytes into 32 bytes of zeros.
///
/// # Note
/// - The loads and stores overlap, so a length only picks one of 4 ways.
#[inline(always)]
const fn copy_short(bytes: &[u8]) -> [u8; 32] {
    debug_assert!(bytes.len() <= 32);

    let mut padded: [u8; 32] = [0; 32];
    let len: usize = bytes.len();
    let source: *const u8 = bytes.as_ptr();
    let target: *mut u8 = padded.as_mut_ptr();
    unsafe {
        if len >= 8 {
            let middle: usize = if len < 16 { len - 8 } else { 8 };
            let late: usize = len.saturating_sub(16);
            core::ptr::copy_nonoverlapping(source, target, 8);
            core::ptr::copy_nonoverlapping(source.add(middle), target.add(middle), 8);
            core::ptr::copy_nonoverlapping(source.add(late), target.add(late), 8);
            core::ptr::copy_nonoverlapping(source.add(len - 8), target.add(len - 8), 8);
        } else if len >= 4 {
            core::ptr::copy_nonoverlapping(source, target, 4);
            core::ptr::copy_nonoverlapping(source.add(len - 4), target.add(len - 4), 4);
        } else if len > 0 {
            *target = *source;
            *target.add(len / 2) = *source.add(len / 2);
            *target.add(len - 1) = *source.add(len - 1);
        }
    }
    padded
}

/// The automaton of UTF-8, as a row of the next states for each byte.
///
/// # Note
/// - A state is the shift of its next state in a row.
/// - So the next state is the row shifted by the state, and the steps chain by a shift.
/// - The states follow the table of well-formed byte sequences of the Unicode standard (3-7).
struct Utf8;

impl Utf8 {
    const STATE_MASK: u64 = 0x3F;

    const ACCEPT: u64 = 0;
    const REJECT: u64 = 6;
    const NEED_1: u64 = 12;
    const NEED_2: u64 = 18;
    const NEED_3: u64 = 24;
    const AFTER_E0: u64 = 30;
    const AFTER_ED: u64 = 36;
    const AFTER_F0: u64 = 42;
    const AFTER_F4: u64 = 48;

    const STATES: [u64; 9] = [
        Self::ACCEPT,
        Self::REJECT,
        Self::NEED_1,
        Self::NEED_2,
        Self::NEED_3,
        Self::AFTER_E0,
        Self::AFTER_ED,
        Self::AFTER_F0,
        Self::AFTER_F4,
    ];

    const ROWS: [u64; 256] = {
        let mut rows: [u64; 256] = [0; 256];
        let mut byte: usize = 0;
        while byte < rows.len() {
            let mut index: usize = 0;
            while index < Self::STATES.len() {
                let state: u64 = Self::STATES[index];
                rows[byte] |= Self::next(state, byte as u8) << state;
                index += 1;
            }
            byte += 1;
        }
        rows
    };

    /// Gets the state after the `byte` in the `state`.
    const fn next(state: u64, byte: u8) -> u64 {
        let is_continue: bool = byte >= 0x80 && byte <= 0xBF;
        match state {
            Self::ACCEPT => match byte {
                0x00..=0x7F => Self::ACCEPT,
                0xC2..=0xDF => Self::NEED_1,
                0xE0 => Self::AFTER_E0,
                0xE1..=0xEC | 0xEE..=0xEF => Self::NEED_2,
                0xED => Self::AFTER_ED,
                0xF0 => Self::AFTER_F0,
                0xF1..=0xF3 => Self::NEED_3,
                0xF4 => Self::AFTER_F4,
                _ => Self::REJECT,
            },
            Self::NEED_1 if is_continue => Self::ACCEPT,
            Self::NEED_2 if is_continue => Self::NEED_1,
            Self::NEED_3 if is_continue => Self::NEED_2,
            Self::AFTER_E0 if byte >= 0xA0 && byte <= 0xBF => Self::NEED_1,
            Self::AFTER_ED if byte >= 0x80 && byte <= 0x9F => Self::NEED_1,
            Self::AFTER_F0 if byte >= 0x90 && byte <= 0xBF => Self::NEED_2,
            Self::AFTER_F4 if byte >= 0x80 && byte <= 0x8F => Self::NEED_2,
            _ => Self::REJECT,
        }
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

/// Checks the `f16` at the `offset` is a value.
///
/// # Errors
/// - The value is not within the `bytes`.
/// - The value is `-0.0`, or is a NaN with the wrong bits.
#[inline]
pub fn check_f16(bytes: &[u8], offset: usize) -> Result<(), Error> {
    check_len_at(bytes, offset, 2)?;
    if Float16::is_valid_bits(unsafe { decode_u16_unchecked(bytes, offset) }) {
        Ok(())
    } else {
        Err(Error::InvalidFloat)
    }
}

/// Checks the `f128` at the `offset` is a value.
///
/// # Errors
/// - The value is not within the `bytes`.
/// - The value is `-0.0`, or is a NaN with the wrong bits.
#[inline]
pub fn check_f128(bytes: &[u8], offset: usize) -> Result<(), Error> {
    check_len_at(bytes, offset, 16)?;
    if Float128::is_valid_bits(unsafe { decode_u128_unchecked(bytes, offset) }) {
        Ok(())
    } else {
        Err(Error::InvalidFloat)
    }
}

/// Checks the value of the fixed-size type `T` at the `offset`.
///
/// # Note
/// - It is for a type whose check has no function of its own. (ex: a `fixed<P, S>`)
///
/// # Errors
/// Returns an error if the value is not within the `bytes`, or is not valid.
#[inline]
pub fn check_value<T>(bytes: &[u8], offset: usize) -> Result<(), Error>
where
    T: Element,
{
    const { assert!(T::SIZE.is_some(), "the type must be of a fixed size") };

    let size: usize = T::SIZE.unwrap_or(0);
    check_len_at(bytes, offset, size)?;
    T::validate_element(unsafe { bytes.get_unchecked(offset..offset + size) })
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

/// Checks the `lens` of the header and of the tail entries of a variable-size struct. Returns their
/// sum.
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
