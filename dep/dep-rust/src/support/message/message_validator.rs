use crate::Error;
use crate::message::{FieldRef, MessageRef};
use crate::support::{check_len, decode_u16_unchecked, decode_u32_unchecked, decode_u64_unchecked};

/// A validator of the bytes of a message, which checks one field at a time.
///
/// # Note
/// - The fields are checked in the order they are stored.
/// - The header is checked in one pass over the fields.
/// - The value of a field isn't validated, since its type isn't known here.
/// - The caller validates the value of each field it knows.
#[must_use]
#[derive(Clone, Debug)]
pub struct MessageValidator<'a> {
    bytes: &'a [u8],
    bits: u64,
    low: usize,
    count: usize,
    ends: usize,
    index: usize,
    tag: u16,
    start: usize,
}

impl<'a> MessageValidator<'a> {
    //! Construction

    /// Creates a new validator of the `bytes`.
    ///
    /// # Errors
    /// - The message has bytes but no fields.
    /// - The `bytes` are shorter than the header.
    /// - The `bytes` are longer than `u32::MAX`.
    #[inline]
    pub fn new(bytes: &'a [u8]) -> Result<Self, Error> {
        let mut validator: Self = Self {
            bytes,
            bits: 0,
            low: 0,
            count: 0,
            ends: 0,
            index: 0,
            tag: 0,
            start: 0,
        };
        if bytes.is_empty() {
            return Ok(validator);
        }
        check_len(bytes, MessageRef::HIGH_TAGS_OFFSET)?;
        let high: usize = usize::from(unsafe { decode_u16_unchecked(bytes, 0) });
        if high > usize::from(u16::MAX - MessageRef::BIT_TAGS) {
            return Err(Error::InvalidMessage);
        }
        validator.bits = unsafe { decode_u64_unchecked(bytes, MessageRef::BITS_OFFSET) };
        validator.low = validator.bits.count_ones() as usize;
        validator.count = validator.low + high;
        if validator.count == 0 {
            return Err(Error::InvalidMessage);
        }
        validator.ends = MessageRef::ends_offset(high);
        validator.start = MessageRef::header_size(validator.count, high);
        check_len(bytes, validator.start)?;
        if bytes.len() > u32::MAX as usize {
            return Err(Error::TooLarge);
        }
        Ok(validator)
    }
}

impl<'a> MessageValidator<'a> {
    //! Fields

    /// Validates the tag and the end of the next field, and returns the field.
    ///
    /// Returns `None` after the last field.
    ///
    /// # Note
    /// - The tags of the bits are valid, so a high tag is the only one that is checked.
    /// - The end is added up as a `u64`, so it can't wrap where a `usize` is 32 bits.
    /// - Where a `usize` is 64 bits, the end is checked once.
    ///
    /// # Errors
    /// - A high tag isn't more than 64, or than the high tag before it.
    /// - The end is before the end ahead of it, or past the end of the bytes.
    #[inline]
    pub fn next_field(&mut self) -> Result<Option<FieldRef<'a>>, Error> {
        if self.index == self.count {
            return Ok(None);
        }
        let tag: u16 = if self.bits != 0 {
            let tag: u16 = self.bits.trailing_zeros() as u16 + 1;
            self.bits &= self.bits - 1;
            tag
        } else {
            let offset: usize =
                MessageRef::HIGH_TAGS_OFFSET + MessageRef::TAG_SIZE * (self.index - self.low);
            let tag: u16 = unsafe { decode_u16_unchecked(self.bytes, offset) };
            if tag <= self.tag.max(MessageRef::BIT_TAGS) {
                return Err(Error::InvalidMessage);
            }
            tag
        };
        let end: u64 = if self.index + 1 == self.count {
            self.bytes.len() as u64
        } else {
            let end_offset: usize = self.ends + MessageRef::END_SIZE * self.index;
            self.ends as u64 + u64::from(unsafe { decode_u32_unchecked(self.bytes, end_offset) })
        };
        if end < self.start as u64 || end > self.bytes.len() as u64 {
            return Err(Error::InvalidEnd);
        }
        let end: usize = end as usize;
        let value: &'a [u8] = unsafe { self.bytes.get_unchecked(self.start..end) };
        self.tag = tag;
        self.start = end;
        self.index += 1;
        Ok(Some(FieldRef::new(tag, value)))
    }
}
