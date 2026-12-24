use crate::io::Source;
use crate::message::{FieldRef, MessageRef, UnknownFields};
use crate::support::{encode_end_unchecked, encode_u16_unchecked, encode_u64_unchecked};
use alloc::vec::Vec;
use core::num::NonZeroU16;

/// A writer of an encoded message, which writes a field at a time in the order of the tag numbers.
///
/// # Note
/// - The unknown fields of the message are written between the fields that are given.
/// - Each unknown field is written where its tag number puts it.
/// - A message mostly has no unknown fields.
/// - A field that is given only tests if there are any unknown fields left.
/// - The bits are added up as the fields are written, and written when the writer is finished.
#[must_use]
#[derive(Debug)]
pub struct MessageEncoder<'a> {
    target: &'a mut [u8],
    unknown_fields: &'a [(u16, Vec<u8>)],
    count: usize,
    ends: usize,
    at: Position,
}

/// The position of a writer, as what it has written.
///
/// # Note
/// - The `index` is of the next field, and the `high` is of the next high tag.
/// - The `bits` are of the fields that are written, and the `end` is of the last value.
#[derive(Copy, Clone, Debug)]
struct Position {
    index: usize,
    high: usize,
    bits: u64,
    end: usize,
}

impl<'a> MessageEncoder<'a> {
    //! Construction

    /// Creates a new writer of a message to the start of the `target`.
    ///
    /// # Note
    /// - The message has the `count` of fields, and the `high` count of high tags.
    ///
    /// # Safety
    /// The encoded message must be within the `target`.
    /// The length of the message must be one that [MessageLen](crate::support::MessageLen) gives.
    /// Exactly the `count` of fields must be written, with the `high` count of high tags.
    #[inline]
    pub unsafe fn new(target: &'a mut [u8], count: usize, high: usize) -> Self {
        unsafe { Self::with_fields(target, count, high, &[]) }
    }

    /// Creates a new writer of a message and its `unknown_fields` to the start of the `target`.
    ///
    /// # Note
    /// - The `count` and the `high` count of high tags are of the fields that are given.
    /// - The writer adds the `unknown_fields` to them, and writes them.
    ///
    /// # Safety
    /// The same as [MessageEncoder::new], for the fields that are given.
    #[inline]
    pub unsafe fn with_unknown_fields(
        target: &'a mut [u8],
        count: usize,
        high: usize,
        unknown_fields: &'a UnknownFields,
    ) -> Self {
        let count: usize = count + unknown_fields.len();
        let high: usize = high + unknown_fields.high_len();
        unsafe { Self::with_fields(target, count, high, unknown_fields.as_slice()) }
    }

    /// Creates a new writer of a message with the `count` of fields, to the start of the `target`.
    ///
    /// # Note
    /// - The `count` and the `high` count of high tags include the `unknown_fields`.
    ///
    /// # Safety
    /// The same as [MessageEncoder::new], with the `unknown_fields`.
    #[inline]
    unsafe fn with_fields(
        target: &'a mut [u8],
        count: usize,
        high: usize,
        unknown_fields: &'a [(u16, Vec<u8>)],
    ) -> Self {
        debug_assert!(high <= count && high <= u16::MAX as usize);

        let ends: usize = MessageRef::ends_offset(high);
        let mut end: usize = 0;
        if count > 0 {
            unsafe { encode_u16_unchecked(high as u16, target, 0) };
            end = MessageRef::header_size(count, high);
        }
        Self {
            target,
            unknown_fields,
            count,
            ends,
            at: Position {
                index: 0,
                high: 0,
                bits: 0,
                end,
            },
        }
    }
}

impl MessageEncoder<'_> {
    //! Fields

    /// Writes the field with the `tag` and the `value`, or nothing if the field is absent.
    ///
    /// # Safety
    /// The `tag` must be more than the tag number of every field written before it.
    #[inline(always)]
    pub unsafe fn encode_field<T>(&mut self, tag: NonZeroU16, value: Option<&T>)
    where
        T: Source + ?Sized,
    {
        let tag: u16 = tag.get();
        if !self.unknown_fields.is_empty() {
            unsafe { self.encode_unknown_fields(Some(tag)) };
        }
        if let Some(value) = value {
            let target: &mut [u8] = unsafe { self.target.get_unchecked_mut(self.at.end..) };
            let len: usize = unsafe { value.encode_source_unchecked(target) };
            self.at = unsafe { Self::end(self.target, self.count, self.ends, self.at, tag, len) };
        }
    }

    /// Writes the encoded `field`.
    ///
    /// # Safety
    /// The same as [MessageEncoder::encode_field].
    #[inline]
    pub(crate) unsafe fn encode_ref(&mut self, field: FieldRef<'_>) {
        self.at = unsafe { Self::encode_bytes(self.target, self.count, self.ends, self.at, field) };
    }

    /// Writes the unknown fields with a tag number less than the `tag`.
    ///
    /// # Note
    /// - The rest of the unknown fields are written without a `tag`.
    ///
    /// # Safety
    /// The same as [MessageEncoder::encode_field], for each of the unknown fields.
    #[inline]
    unsafe fn encode_unknown_fields(&mut self, tag: Option<u16>) {
        (self.unknown_fields, self.at) = unsafe {
            Self::encode_fields(
                self.target,
                self.unknown_fields,
                self.count,
                self.ends,
                self.at,
                tag,
            )
        };
    }
}

impl MessageEncoder<'_> {
    //! State
    //!
    //! # Note
    //! - The functions of this block take the position of a writer by value and return the new one.
    //! - The function that writes the unknown fields isn't inlined.
    //! - A reference to the writer in a function that isn't inlined keeps its state in memory.
    //! - The state would be kept in memory even for a message without unknown fields.
    //! - A message mostly has no unknown fields, so the one that writes them is cold.

    /// Writes the first of the `fields` to a message of the `count` of fields in the `target`.
    ///
    /// Returns the fields that are left, then the new position.
    ///
    /// # Note
    /// - The first fields are those with a tag number less than the `tag`.
    /// - All of the `fields` are written without a `tag`.
    ///
    /// # Safety
    /// The same as [MessageEncoder::encode_field], for each of the fields.
    #[cold]
    #[inline(never)]
    unsafe fn encode_fields<'f>(
        target: &mut [u8],
        mut fields: &'f [(u16, Vec<u8>)],
        count: usize,
        ends: usize,
        mut at: Position,
        tag: Option<u16>,
    ) -> (&'f [(u16, Vec<u8>)], Position) {
        while let Some(((field_tag, value), rest)) = fields.split_first() {
            if tag.is_some_and(|tag: u16| *field_tag >= tag) {
                break;
            }
            fields = rest;
            let field: FieldRef<'_> = FieldRef::new(*field_tag, value.as_slice());
            at = unsafe { Self::encode_bytes(target, count, ends, at, field) };
        }
        (fields, at)
    }

    /// Writes the tag number and the value of the `field`. Returns the new position.
    ///
    /// # Safety
    /// The same as [MessageEncoder::encode_field].
    #[inline]
    unsafe fn encode_bytes(
        target: &mut [u8],
        count: usize,
        ends: usize,
        at: Position,
        field: FieldRef<'_>,
    ) -> Position {
        let value: &[u8] = field.value();
        unsafe {
            core::ptr::copy_nonoverlapping(
                value.as_ptr(),
                target.as_mut_ptr().add(at.end),
                value.len(),
            );
            Self::end(target, count, ends, at, field.tag(), value.len())
        }
    }

    /// Ends the field with the `tag`, whose value of the `len` is written.
    ///
    /// Returns the new position.
    ///
    /// # Note
    /// - A tag that is a bit is added to the bits, and a high tag is written.
    /// - The tag is a constant where the function is inlined, so the other way is never compiled.
    /// - The last field has no end, since it ends where the message does.
    ///
    /// # Safety
    /// The same as [MessageEncoder::encode_field].
    #[inline(always)]
    unsafe fn end(
        target: &mut [u8],
        count: usize,
        ends: usize,
        mut at: Position,
        tag: u16,
        len: usize,
    ) -> Position {
        debug_assert!(at.index < count);

        if MessageRef::is_bit_tag(tag) {
            at.bits |= unsafe { MessageRef::tag_bit(tag) };
        } else {
            let tag_offset: usize = MessageRef::HIGH_TAGS_OFFSET + MessageRef::TAG_SIZE * at.high;
            unsafe { encode_u16_unchecked(tag, target, tag_offset) };
            at.high += 1;
        }
        at.end += len;
        if at.index + 1 < count {
            let end_offset: usize = ends + MessageRef::END_SIZE * at.index;
            unsafe { encode_end_unchecked(at.end - ends, target, end_offset) };
        }
        at.index += 1;
        at
    }
}

impl MessageEncoder<'_> {
    //! Finish

    /// Writes the rest of the unknown fields and the bits. Returns the length of the encoded
    /// message.
    #[must_use]
    #[inline]
    pub fn finish(mut self) -> usize {
        if !self.unknown_fields.is_empty() {
            unsafe { self.encode_unknown_fields(None) };
        }
        debug_assert!(self.at.index == self.count);
        debug_assert!(MessageRef::ends_offset(self.at.high) == self.ends);

        if self.count > 0 {
            unsafe { encode_u64_unchecked(self.at.bits, self.target, MessageRef::BITS_OFFSET) };
        }
        self.at.end
    }
}
