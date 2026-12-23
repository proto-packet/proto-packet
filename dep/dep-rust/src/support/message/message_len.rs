use crate::Error;
use crate::io::{Element, Source};
use crate::message::{MessageRef, UnknownFields};
use core::num::NonZeroU16;

/// The length of an encoded message, which is added up a field at a time.
///
/// # Note
/// - A sum of values that is too large stays at `usize::MAX`.
/// - So the fields are added without a test, and [MessageLen::encoded_len] rejects the sum.
/// - The values of a fixed size are added up on their own, as a plain sum.
/// - A message mostly has few of its fields.
/// - So a plain sum of the fields a message doesn't have costs next to nothing.
#[must_use]
#[derive(Copy, Clone, Eq, PartialEq, Hash, Debug, Default)]
pub struct MessageLen {
    count: usize,
    high: usize,
    fixed: u64,
    values: usize,
}

impl MessageLen {
    //! Constants

    /// The most that a value of a fixed size adds to the sum.
    ///
    /// # Note
    /// - A message with a value this large is too large.
    /// - So the sum of the values of `u16::MAX` fields can't overflow.
    const MAX_FIXED_SIZE: u64 = 1 << 32;
}

impl MessageLen {
    //! Construction

    /// Creates the length of a message with the `count` of fields and the `high` count of high
    /// tags.
    ///
    /// # Note
    /// - The values of the fields are added with [MessageLen::add_value].
    #[inline]
    pub const fn with_counts(count: usize, high: usize) -> Self {
        debug_assert!(high <= count);

        Self {
            count,
            high,
            fixed: 0,
            values: 0,
        }
    }
}

impl MessageLen {
    //! Fields

    /// Adds the field with the `value`, or nothing if the field is absent.
    ///
    /// # Note
    /// - The field is counted here, so the length is made with `default`, not with a count.
    ///
    /// # Errors
    /// Returns an error if the `value` can't be encoded.
    #[inline]
    pub fn add_field<T>(&mut self, tag: NonZeroU16, value: Option<&T>) -> Result<(), Error>
    where
        T: Source + ?Sized,
    {
        if let Some(value) = value {
            self.add_field_len(tag.get(), value.source_len()?);
        }
        Ok(())
    }

    /// Adds the `value` of a field that is already counted, or nothing if the field is absent.
    ///
    /// # Note
    /// - A value of a fixed size is added without a test of the field, as its size or as 0.
    /// - The function is called once for each of the `count` fields of [MessageLen::with_counts].
    ///
    /// # Errors
    /// Returns an error if the `value` can't be encoded.
    #[inline(always)]
    pub fn add_value<T>(&mut self, value: Option<&T>) -> Result<(), Error>
    where
        T: Source + ?Sized,
    {
        match T::Native::SIZE {
            Some(size) => {
                debug_assert!(
                    value.is_none_or(
                        |value: &T| matches!(value.source_len(), Ok(len) if len == size)
                    )
                );

                let size: u64 = if size as u64 > Self::MAX_FIXED_SIZE {
                    Self::MAX_FIXED_SIZE
                } else {
                    size as u64
                };
                self.fixed += u64::from(value.is_some()) * size;
            }
            None => {
                if let Some(value) = value {
                    self.values = self.values.saturating_add(value.source_len()?);
                }
            }
        }
        Ok(())
    }

    /// Adds the field with the `value`, or nothing if the field is absent.
    ///
    /// # Note
    /// - The field is counted here, so the length is made with `default`, not with a count.
    /// - The `value` has the `levels` that are left for it.
    ///
    /// # Errors
    /// Returns an error if the `value` can't be encoded, or if it needs more than the `levels`.
    #[inline]
    pub fn add_field_nested<T>(
        &mut self,
        tag: NonZeroU16,
        value: Option<&T>,
        levels: usize,
    ) -> Result<(), Error>
    where
        T: Source + ?Sized,
    {
        if let Some(value) = value {
            self.add_field_len(tag.get(), value.source_len_nested(levels)?);
        }
        Ok(())
    }

    /// Adds the `value` of a field that is already counted, or nothing if the field is absent.
    ///
    /// # Note
    /// - The function is called once for each of the `count` fields of [MessageLen::with_counts].
    /// - The `value` has the `levels` that are left for it.
    /// - The length of a value of a fixed size is gotten too, for its levels.
    ///
    /// # Errors
    /// Returns an error if the `value` can't be encoded, or if it needs more than the `levels`.
    #[inline(always)]
    pub fn add_value_nested<T>(&mut self, value: Option<&T>, levels: usize) -> Result<(), Error>
    where
        T: Source + ?Sized,
    {
        if let Some(value) = value {
            self.values = self.values.saturating_add(value.source_len_nested(levels)?);
        }
        Ok(())
    }

    /// Adds each of the `unknown_fields`.
    #[inline]
    pub fn add_unknown_fields(&mut self, unknown_fields: &UnknownFields) {
        for (tag, value) in unknown_fields.as_slice() {
            self.add_field_len(*tag, value.len());
        }
    }

    /// Adds a field with the `tag` and a value of the `len`.
    #[inline]
    const fn add_field_len(&mut self, tag: u16, len: usize) {
        self.count += 1;
        self.high += !MessageRef::is_bit_tag(tag) as usize;
        self.values = self.values.saturating_add(len);
    }
}

impl MessageLen {
    //! Length

    /// Gets the length of the encoded message, which is 0 for a message without fields.
    ///
    /// # Errors
    /// - The message would have more than `u16::MAX` fields.
    /// - The message would be more than `u32::MAX` bytes.
    #[inline]
    pub fn encoded_len(&self) -> Result<usize, Error> {
        if self.count == 0 {
            return Ok(0);
        }
        if self.count > u16::MAX as usize {
            return Err(Error::TooLarge);
        }
        let len: u64 = (MessageRef::header_size(self.count, self.high) as u64)
            .saturating_add(self.fixed)
            .saturating_add(self.values as u64);
        if len <= u64::from(u32::MAX) {
            Ok(len as usize)
        } else {
            Err(Error::TooLarge)
        }
    }
}
