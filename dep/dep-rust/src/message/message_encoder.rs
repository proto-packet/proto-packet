use crate::build::Source;
use crate::io::{encode_end_unchecked, encode_u16_unchecked};
use crate::message::{FieldRef, MessageRef, UnknownFields};

/// A writer of an encoded message, which writes a field at a time in the order of the tag numbers.
///
/// # Note
/// - The unknown fields of the message are written between the fields that are given.
/// - Each unknown field is written where its tag number puts it.
/// - A message mostly has no unknown fields.
/// - A field that is given only tests if there are any unknown fields left.
#[must_use]
#[derive(Debug)]
pub struct MessageEncoder<'a> {
    target: &'a mut [u8],
    unknown_fields: &'a [(u16, Vec<u8>)],
    count: usize,
    index: usize,
    end: usize,
}

impl<'a> MessageEncoder<'a> {
    //! Construction

    /// Creates a new writer of a message with the `count` of fields, to the start of the `target`.
    ///
    /// # Safety
    /// The encoded message must be within the `target`.
    /// The length of the message must be one that [MessageLen](crate::message::MessageLen) gives.
    /// Exactly the `count` of fields must be written.
    #[inline]
    pub unsafe fn new(target: &'a mut [u8], count: usize) -> Self {
        unsafe { Self::with_fields(target, count, &[]) }
    }

    /// Creates a new writer of a message with the `count` of fields, to the start of the `target`.
    ///
    /// # Note
    /// - The `count` includes the `unknown_fields`, which the writer writes.
    ///
    /// # Safety
    /// The encoded message must be within the `target`.
    /// The length of the message must be one that [MessageLen](crate::message::MessageLen) gives.
    /// Exactly the `count` of fields must be written, with the `unknown_fields`.
    #[inline]
    pub unsafe fn with_unknown_fields(
        target: &'a mut [u8],
        count: usize,
        unknown_fields: &'a UnknownFields,
    ) -> Self {
        unsafe { Self::with_fields(target, count, unknown_fields.as_slice()) }
    }

    /// Creates a new writer of a message with the `count` of fields, to the start of the `target`.
    ///
    /// # Note
    /// - The `count` includes the `unknown_fields`, which the writer writes.
    ///
    /// # Safety
    /// The same as [MessageEncoder::with_unknown_fields].
    #[inline]
    unsafe fn with_fields(
        target: &'a mut [u8],
        count: usize,
        unknown_fields: &'a [(u16, Vec<u8>)],
    ) -> Self {
        debug_assert!(count <= u16::MAX as usize);

        let mut end: usize = 0;
        if count > 0 {
            unsafe { encode_u16_unchecked(count as u16, target, 0) };
            end = MessageRef::header_size(count);
        }
        Self {
            target,
            unknown_fields,
            count,
            index: 0,
            end,
        }
    }
}

impl MessageEncoder<'_> {
    //! Fields

    /// Writes the field with the `tag` & the `value`, or nothing if the field is absent.
    ///
    /// # Safety
    /// The `tag` must be more than the tag number of every field written before it.
    #[inline(always)]
    pub unsafe fn encode_field<T>(&mut self, tag: u16, value: Option<&T>)
    where
        T: Source,
    {
        if !self.unknown_fields.is_empty() {
            unsafe { self.encode_unknown_fields(Some(tag)) };
        }
        if let Some(value) = value {
            let target: &mut [u8] = unsafe { self.target.get_unchecked_mut(self.end..) };
            let len: usize = unsafe { value.encode_source_unchecked(target) };
            unsafe { self.end_field(tag, len) };
        }
    }

    /// Writes the `field`.
    ///
    /// # Safety
    /// The tag number of the `field` must be more than that of every field written before it.
    #[inline]
    pub unsafe fn encode_field_ref(&mut self, field: FieldRef<'_>) {
        if !self.unknown_fields.is_empty() {
            unsafe { self.encode_unknown_fields(Some(field.tag())) };
        }
        unsafe { self.encode_value(field) };
    }

    /// Writes the unknown fields with a tag number less than the `tag`.
    ///
    /// # Note
    /// - The rest of the unknown fields are written without a `tag`.
    ///
    /// # Safety
    /// The same as [MessageEncoder::encode_field_ref], for each of the unknown fields.
    #[inline]
    unsafe fn encode_unknown_fields(&mut self, tag: Option<u16>) {
        (self.unknown_fields, self.index, self.end) = unsafe {
            Self::encode_fields(
                self.target,
                self.unknown_fields,
                self.count,
                self.index,
                self.end,
                tag,
            )
        };
    }

    /// Writes the tag number & the value of the `field`.
    ///
    /// # Safety
    /// The same as [MessageEncoder::encode_field_ref].
    #[inline]
    unsafe fn encode_value(&mut self, field: FieldRef<'_>) {
        (self.index, self.end) =
            unsafe { Self::encode_bytes(self.target, self.count, self.index, self.end, field) };
    }

    /// Ends the field with the `tag`, whose value of the `len` is written.
    ///
    /// # Safety
    /// The same as [MessageEncoder::encode_field_ref].
    #[inline(always)]
    unsafe fn end_field(&mut self, tag: u16, len: usize) {
        (self.index, self.end) =
            unsafe { Self::end(self.target, self.count, self.index, self.end, tag, len) };
    }
}

impl MessageEncoder<'_> {
    //! State
    //!
    //! # Note
    //! - The functions of this block take the state of a writer by value & return the new one.
    //! - The function that writes the unknown fields isn't inlined.
    //! - A reference to the writer in a function that isn't inlined keeps its state in memory.
    //! - The state would be kept in memory even for a message without unknown fields.
    //! - A message mostly has no unknown fields, so the one that writes them is cold.

    /// Writes the first of the `fields` to a message of the `count` of fields in the `target`.
    ///
    /// Returns the fields that are left, then the new index & end.
    ///
    /// # Note
    /// - The first fields are those with a tag number less than the `tag`.
    /// - All of the `fields` are written without a `tag`.
    /// - The `index` & the `end` are of the fields that are written.
    ///
    /// # Safety
    /// The same as [MessageEncoder::encode_field_ref], for each of the fields.
    #[cold]
    #[inline(never)]
    unsafe fn encode_fields<'f>(
        target: &mut [u8],
        mut fields: &'f [(u16, Vec<u8>)],
        count: usize,
        mut index: usize,
        mut end: usize,
        tag: Option<u16>,
    ) -> (&'f [(u16, Vec<u8>)], usize, usize) {
        while let Some(((field_tag, value), rest)) = fields.split_first() {
            if tag.is_some_and(|tag: u16| *field_tag >= tag) {
                break;
            }
            fields = rest;
            let field: FieldRef<'_> = FieldRef::new(*field_tag, value.as_slice());
            (index, end) = unsafe { Self::encode_bytes(target, count, index, end, field) };
        }
        (fields, index, end)
    }

    /// Writes the tag number & the value of the `field`. Returns the new index & end.
    ///
    /// # Safety
    /// The same as [MessageEncoder::encode_field_ref].
    #[inline]
    unsafe fn encode_bytes(
        target: &mut [u8],
        count: usize,
        index: usize,
        end: usize,
        field: FieldRef<'_>,
    ) -> (usize, usize) {
        let value: &[u8] = field.value();
        unsafe {
            std::ptr::copy_nonoverlapping(
                value.as_ptr(),
                target.as_mut_ptr().add(end),
                value.len(),
            );
            Self::end(target, count, index, end, field.tag(), value.len())
        }
    }

    /// Ends the field with the `tag`, whose value of the `len` is written.
    ///
    /// Returns the new index & end.
    ///
    /// # Note
    /// - The last field has no end, since it ends where the message does.
    ///
    /// # Safety
    /// The same as [MessageEncoder::encode_field_ref].
    #[inline(always)]
    unsafe fn end(
        target: &mut [u8],
        count: usize,
        index: usize,
        end: usize,
        tag: u16,
        len: usize,
    ) -> (usize, usize) {
        debug_assert!(index < count);

        let tag_offset: usize = MessageRef::TAG_SIZE * (index + 1);
        unsafe { encode_u16_unchecked(tag, target, tag_offset) };
        let end: usize = end + len;
        if index + 1 < count {
            let ends: usize = MessageRef::ends_offset(count);
            let end_offset: usize = ends + MessageRef::END_SIZE * index;
            unsafe { encode_end_unchecked(end - ends, target, end_offset) };
        }
        (index + 1, end)
    }
}

impl MessageEncoder<'_> {
    //! Finish

    /// Writes the rest of the unknown fields. Returns the length of the encoded message.
    #[must_use]
    #[inline]
    pub fn finish(mut self) -> usize {
        if !self.unknown_fields.is_empty() {
            unsafe { self.encode_unknown_fields(None) };
        }
        debug_assert!(self.index == self.count);

        self.end
    }
}
