use crate::Error;
use crate::message::{FieldRef, MessageRef};
use crate::support::{check_len, decode_u16_unchecked, decode_u32_unchecked};

/// A validator of the bytes of a message, which checks one field at a time.
///
/// # Note
/// - The fields are checked in the order they are stored.
/// - The count, the tags & the ends are checked in one pass over the fields.
/// - The value of a field isn't validated, since its type isn't known here.
/// - The caller validates the value of each field it knows.
#[must_use]
#[derive(Clone, Debug)]
pub struct MessageValidator<'a> {
    bytes: &'a [u8],
    count: usize,
    index: usize,
    tag: u16,
    start: usize,
}

impl<'a> MessageValidator<'a> {
    //! Construction

    /// Creates a new validator of the `bytes`.
    ///
    /// # Errors
    /// - The count is 0.
    /// - The `bytes` are shorter than the count, the tags & the ends.
    /// - The `bytes` are longer than `u32::MAX`.
    #[inline]
    pub fn new(bytes: &'a [u8]) -> Result<Self, Error> {
        let mut validator: Self = Self {
            bytes,
            count: 0,
            index: 0,
            tag: 0,
            start: 0,
        };
        if bytes.is_empty() {
            return Ok(validator);
        }
        check_len(bytes, MessageRef::TAG_SIZE)?;
        validator.count = usize::from(unsafe { decode_u16_unchecked(bytes, 0) });
        if validator.count == 0 {
            return Err(Error::InvalidMessage);
        }
        validator.start = MessageRef::header_size(validator.count);
        check_len(bytes, validator.start)?;
        if bytes.len() > u32::MAX as usize {
            return Err(Error::TooLarge);
        }
        Ok(validator)
    }
}

impl<'a> MessageValidator<'a> {
    //! Fields

    /// Validates the tag & the end of the next field, & returns the field.
    ///
    /// Returns `None` after the last field.
    ///
    /// # Note
    /// - The end is added up as a `u64`, so it can't wrap where a `usize` is 32 bits.
    /// - Where a `usize` is 64 bits, the end is checked once.
    ///
    /// # Errors
    /// - The tag isn't more than the tag before it.
    /// - The end is before the end ahead of it, or past the end of the bytes.
    #[inline]
    pub fn next_field(&mut self) -> Result<Option<FieldRef<'a>>, Error> {
        if self.index == self.count {
            return Ok(None);
        }
        let tag_offset: usize = MessageRef::TAG_SIZE * (self.index + 1);
        let tag: u16 = unsafe { decode_u16_unchecked(self.bytes, tag_offset) };
        if tag <= self.tag {
            return Err(Error::InvalidMessage);
        }
        let end: u64 = if self.index + 1 == self.count {
            self.bytes.len() as u64
        } else {
            let ends: usize = MessageRef::ends_offset(self.count);
            let end_offset: usize = ends + MessageRef::END_SIZE * self.index;
            ends as u64 + u64::from(unsafe { decode_u32_unchecked(self.bytes, end_offset) })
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
