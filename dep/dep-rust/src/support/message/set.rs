use crate::Error;
use crate::io::Source;
use crate::message::MessageRef;
use crate::support::{
    FIELD_LEVELS, check_struct_len, decode_u32_unchecked, encode_u16_unchecked,
    encode_u32_unchecked, set_encoded, set_tail_unchecked,
};
use std::cmp::Ordering;
use std::collections::TryReserveError;
use std::num::NonZeroU16;

/// Sets the field with the `tag` of the encoded message in the `bytes` to the `value`.
///
/// # Note
/// - An absent `value` removes the field.
/// - A short value is encoded on the stack, so a number or an enum is set without a new vec.
/// - The message is one that nothing holds, so the `value` is a level below the first.
///
/// # Errors
/// - The `value` can't be encoded or needs too many levels.
/// - The message would be more than `u32::MAX` bytes, or can't be allocated.
///
/// # Safety
/// The `bytes` must be a valid message, & the `value` must be of the type of the field.
pub unsafe fn set_field_unchecked<S>(
    bytes: &mut Vec<u8>,
    tag: NonZeroU16,
    value: Option<&S>,
) -> Result<(), Error>
where
    S: Source + ?Sized,
{
    let Some(value) = value else {
        return unsafe { set_field_value_unchecked(bytes, tag, None) };
    };
    let len: usize = value.source_len_nested(FIELD_LEVELS)?;
    unsafe {
        set_encoded(value, len, |encoded: &[u8]| {
            set_field_value_unchecked(bytes, tag, Some(encoded))
        })
    }
}

/// Sets the field with the `tag` of the encoded message in the `bytes` to the bytes of the `value`.
///
/// # Note
/// - An absent `value` removes the field.
/// - A field the message has is set in place.
/// - The value of a field the message has is written over, or the bytes after it move once.
/// - A field that is added or removed changes the size of the tags & the ends.
/// - A field that is added or removed moves the bytes of the message in place.
///
/// # Errors
/// Returns an error if the message would be more than `u32::MAX` bytes, or can't be allocated.
///
/// # Safety
/// The `bytes` must be a valid message, & the `value` must be valid for the type of the field.
pub unsafe fn set_field_value_unchecked(
    bytes: &mut Vec<u8>,
    tag: NonZeroU16,
    value: Option<&[u8]>,
) -> Result<(), Error> {
    let tag: u16 = tag.get();
    let message: MessageRef<'_> = unsafe { MessageRef::new_unchecked(bytes.as_slice()) };
    match (message.search(tag), value) {
        (Ok(index), Some(value)) => {
            let count: usize = message.len();
            unsafe {
                set_tail_unchecked(
                    bytes,
                    MessageRef::ends_offset(count),
                    count - 1,
                    index,
                    value,
                )
            }
        }
        (Err(_), None) => Ok(()),
        (Ok(index), None) => {
            unsafe { remove_field_unchecked(bytes, index) };
            Ok(())
        }
        (Err(index), Some(value)) => unsafe { add_field_unchecked(bytes, index, tag, value) },
    }
}

/// Removes the field with the `tag` from the encoded message in the `bytes`, if it has the field.
///
/// # Note
/// - The bytes after the field move in place, so nothing is allocated.
///
/// # Safety
/// The `bytes` must be a valid message.
pub unsafe fn clear_field_unchecked(bytes: &mut Vec<u8>, tag: NonZeroU16) {
    let message: MessageRef<'_> = unsafe { MessageRef::new_unchecked(bytes.as_slice()) };
    if let Ok(index) = message.search(tag.get()) {
        unsafe { remove_field_unchecked(bytes, index) };
    }
}

/// Adds the field with the `tag` & the encoded `value` to the encoded message in the `bytes`.
///
/// # Note
/// - The field is added in place, at the `index` of its tag.
/// - The values after the field move by the size of a tag, an end & the value.
/// - The values before the field move by the size of a tag & an end.
/// - Each end is written again from the end it had.
/// - No value is copied twice, & nothing is encoded again.
///
/// # Errors
/// Returns an error if the message would be more than `u32::MAX` bytes, or can't be allocated.
///
/// # Safety
/// The `bytes` must be a valid message without the field.
/// The `index` must be where the `tag` is in the order of the tags.
unsafe fn add_field_unchecked(
    bytes: &mut Vec<u8>,
    index: usize,
    tag: u16,
    value: &[u8],
) -> Result<(), Error> {
    let count: usize = unsafe { MessageRef::new_unchecked(bytes.as_slice()) }.len();
    if count == 0 {
        return add_first_field(bytes, tag, value);
    }
    let layout: Layout = Layout::new(bytes, count);
    let added: usize = MessageRef::TAG_SIZE + MessageRef::END_SIZE;
    let new_len: usize = check_struct_len(layout.len + added + value.len())?;
    let start: usize = layout.start(bytes, index);
    let at: usize = layout.ends + start;

    reserve(bytes, new_len)?;
    bytes.resize(new_len, 0);
    bytes.copy_within(at..layout.len, at + added + value.len());
    bytes[at + added..at + added + value.len()].copy_from_slice(value);
    bytes.copy_within(layout.values..at, layout.values + added);
    unsafe { layout.write_added_ends(bytes, index, start, value.len()) };
    unsafe { layout.write_added_tag(bytes, index, tag) };
    Ok(())
}

/// Adds the field with the `tag` & the encoded `value` to the empty message of the `bytes`.
///
/// # Errors
/// Returns an error if the message would be more than `u32::MAX` bytes, or can't be allocated.
fn add_first_field(bytes: &mut Vec<u8>, tag: u16, value: &[u8]) -> Result<(), Error> {
    let len: usize = check_struct_len(MessageRef::header_size(1) + value.len())?;
    reserve(bytes, len)?;
    bytes.extend_from_slice(&1u16.to_le_bytes());
    bytes.extend_from_slice(&tag.to_le_bytes());
    bytes.extend_from_slice(value);
    Ok(())
}

/// Removes the field at the `index` of the encoded message in the `bytes`, in place.
///
/// # Note
/// - The values after the field move by the size of a tag, an end & the value.
/// - The values before the field move by the size of a tag & an end.
/// - Each end is written again from the end it had.
/// - A message without fields has no bytes.
///
/// # Safety
/// The `bytes` must be a valid message, & the `index` must be less than its number of fields.
unsafe fn remove_field_unchecked(bytes: &mut Vec<u8>, index: usize) {
    let count: usize = unsafe { MessageRef::new_unchecked(bytes.as_slice()) }.len();
    debug_assert!(index < count);

    if count == 1 {
        bytes.clear();
        return;
    }
    let layout: Layout = Layout::new(bytes, count);
    let removed: usize = MessageRef::TAG_SIZE + MessageRef::END_SIZE;
    let start: usize = layout.start(bytes, index);
    let len: usize = layout.end(bytes, index) - start;
    let (from, to): (usize, usize) = (layout.ends + start, layout.ends + start + len);

    unsafe { layout.write_removed_tag(bytes, index) };
    unsafe { layout.write_removed_ends(bytes, index, len) };
    bytes.copy_within(layout.values..from, layout.values - removed);
    bytes.copy_within(to..layout.len, from - removed);
    bytes.truncate(layout.len - removed - len);
}

/// The layout of an encoded message with fields, before a field is added or removed.
///
/// # Note
/// - The end of a value counts from the start of the end list, as each end does.
#[derive(Copy, Clone, Debug)]
struct Layout {
    count: usize,
    ends: usize,
    values: usize,
    len: usize,
}

impl Layout {
    //! Construction

    /// Creates the layout of the message of the `bytes` with the `count` of fields.
    fn new(bytes: &[u8], count: usize) -> Self {
        debug_assert!(count > 0);

        Self {
            count,
            ends: MessageRef::ends_offset(count),
            values: MessageRef::header_size(count),
            len: bytes.len(),
        }
    }
}

impl Layout {
    //! Values

    /// Gets the end of the value of the `field` from the end list of the `bytes`.
    ///
    /// # Note
    /// - The value of the last field ends at the end of the message.
    fn end(&self, bytes: &[u8], field: usize) -> usize {
        if field + 1 < self.count {
            let offset: usize = self.ends + MessageRef::END_SIZE * field;
            unsafe { decode_u32_unchecked(bytes, offset) as usize }
        } else {
            self.len - self.ends
        }
    }

    /// Gets the start of the value of the field at the `index` from the end list of the `bytes`.
    fn start(&self, bytes: &[u8], index: usize) -> usize {
        if index == 0 {
            self.values - self.ends
        } else {
            self.end(bytes, index - 1)
        }
    }
}

impl Layout {
    //! Add

    /// Writes the ends of the `bytes` once the value at the `start` of the `len` is added.
    ///
    /// # Note
    /// - The value is added at the `index`, & the end list moves a tag later.
    /// - Each new end is a tag later than its old end, & the value later after the `index`.
    /// - So the ends are written from the last, & no old end is written over before it is read.
    ///
    /// # Safety
    /// The `bytes` must have the room for the end list of the added field.
    unsafe fn write_added_ends(&self, bytes: &mut [u8], index: usize, start: usize, len: usize) {
        let shift: usize = MessageRef::END_SIZE;
        for field in (0..self.count).rev() {
            let end: usize = match field.cmp(&index) {
                Ordering::Less => self.end(bytes, field) + shift,
                Ordering::Equal => start + shift + len,
                Ordering::Greater => self.end(bytes, field - 1) + shift + len,
            };
            let offset: usize = self.ends + MessageRef::TAG_SIZE + MessageRef::END_SIZE * field;
            unsafe { encode_u32_unchecked(end as u32, bytes, offset) };
        }
    }

    /// Writes the `tag` of the field added at the `index` of the `bytes`, & the count.
    ///
    /// # Safety
    /// The end list must have moved a tag later already.
    unsafe fn write_added_tag(&self, bytes: &mut [u8], index: usize, tag: u16) {
        let tag_offset: usize = MessageRef::TAG_SIZE + MessageRef::TAG_SIZE * index;
        bytes.copy_within(tag_offset..self.ends, tag_offset + MessageRef::TAG_SIZE);
        unsafe { encode_u16_unchecked(tag, bytes, tag_offset) };
        unsafe { encode_u16_unchecked((self.count + 1) as u16, bytes, 0) };
    }
}

impl Layout {
    //! Remove

    /// Removes the tag of the field at the `index` of the `bytes`, & writes the count.
    ///
    /// # Safety
    /// The `index` must be less than the count.
    unsafe fn write_removed_tag(&self, bytes: &mut [u8], index: usize) {
        let tag_offset: usize = MessageRef::TAG_SIZE + MessageRef::TAG_SIZE * index;
        bytes.copy_within(tag_offset + MessageRef::TAG_SIZE..self.ends, tag_offset);
        unsafe { encode_u16_unchecked((self.count - 1) as u16, bytes, 0) };
    }

    /// Writes the ends of the `bytes` once the value of the `len` at the `index` is removed.
    ///
    /// # Note
    /// - The end list moves a tag earlier, & loses the end of the field.
    /// - Each new end is a tag earlier than its old end, & the value earlier after the `index`.
    /// - So the ends are written from the first, & no old end is written over before it is read.
    ///
    /// # Safety
    /// The `index` must be less than the count, which is more than 1.
    unsafe fn write_removed_ends(&self, bytes: &mut [u8], index: usize, len: usize) {
        let shift: usize = MessageRef::END_SIZE;
        for field in 0..self.count - 2 {
            let old: usize = if field < index { field } else { field + 1 };
            let end: usize = if old > index {
                self.end(bytes, old) - shift - len
            } else {
                self.end(bytes, old) - shift
            };
            let offset: usize = self.ends - MessageRef::TAG_SIZE + MessageRef::END_SIZE * field;
            unsafe { encode_u32_unchecked(end as u32, bytes, offset) };
        }
    }
}

/// Reserves the capacity for the `bytes` to have the `len`.
///
/// # Errors
/// Returns an error if the capacity can't be allocated.
fn reserve(bytes: &mut Vec<u8>, len: usize) -> Result<(), Error> {
    bytes
        .try_reserve(len.saturating_sub(bytes.len()))
        .map_err(|_: TryReserveError| Error::TooLarge)
}
