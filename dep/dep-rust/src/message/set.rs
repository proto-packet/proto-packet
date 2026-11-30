use crate::DecodeError;
use crate::io::Element;
use crate::io::{
    FIELD_LEVELS, check_struct_len, decode_u32_unchecked, encode_list_unchecked,
    encode_u16_unchecked, encode_u32_unchecked, list_len_nested, set_encoded, set_tail_unchecked,
};
use crate::message::MessageRef;
use std::cmp::Ordering;

/// Sets the field with the `tag` of the encoded message in the `bytes` to the `value`.
///
/// # Note
/// - An absent `value` removes the field.
/// - A short value is encoded on the stack, so a number or an enum is set without a new vec.
/// - The message is one that nothing holds, so the `value` is a level below the first.
///
/// # Errors
/// - The `value` can't be encoded or needs too many levels.
/// - The message would be more than `u32::MAX` bytes.
///
/// # Safety
/// The `bytes` must be a valid message.
pub unsafe fn set_field_unchecked<T>(
    bytes: &mut Vec<u8>,
    tag: u16,
    value: Option<&T>,
) -> Result<(), DecodeError>
where
    T: Element,
{
    let Some(value) = value else {
        return unsafe { set_field_value_unchecked(bytes, tag, None) };
    };
    set_encoded(
        value.element_len_nested(FIELD_LEVELS)?,
        |target: &mut [u8]| {
            unsafe { value.encode_element_unchecked(target) };
        },
        |encoded: &[u8]| unsafe { set_field_value_unchecked(bytes, tag, Some(encoded)) },
    )
}

/// Sets the `string` field with the `tag` of the encoded message in the `bytes` to the `value`.
///
/// # Note
/// - An absent `value` removes the field.
///
/// # Errors
/// Returns an error if the message would be more than `u32::MAX` bytes.
///
/// # Safety
/// The `bytes` must be a valid message.
pub unsafe fn set_string_field_unchecked(
    bytes: &mut Vec<u8>,
    tag: u16,
    value: Option<&str>,
) -> Result<(), DecodeError> {
    unsafe { set_field_value_unchecked(bytes, tag, value.map(str::as_bytes)) }
}

/// Sets the list field with the `tag` of the encoded message in the `bytes` to the `value`.
///
/// # Note
/// - An absent `value` removes the field.
/// - The message is one that nothing holds.
/// - The elements of the `value` are a level below the first.
///
/// # Errors
/// - The `value` can't be encoded or needs too many levels.
/// - The message would be more than `u32::MAX` bytes.
///
/// # Safety
/// The `bytes` must be a valid message.
pub unsafe fn set_list_field_unchecked<T>(
    bytes: &mut Vec<u8>,
    tag: u16,
    value: Option<&[T]>,
) -> Result<(), DecodeError>
where
    T: Element,
{
    let Some(value) = value else {
        return unsafe { set_field_value_unchecked(bytes, tag, None) };
    };
    set_encoded(
        list_len_nested(value, FIELD_LEVELS)?,
        |target: &mut [u8]| {
            unsafe { encode_list_unchecked(value, target, 0) };
        },
        |encoded: &[u8]| unsafe { set_field_value_unchecked(bytes, tag, Some(encoded)) },
    )
}

/// Sets the field with the `tag` of the encoded message in the `bytes` to the bytes of the `value`.
///
/// # Note
/// - An absent `value` removes the field.
/// - A field the message has is set in place.
/// - The value of a field the message has is written over, or the bytes after it move once.
/// - A field that is added or removed changes the size of the tags & the ends.
/// - The message is written again for a field that is added or removed.
///
/// # Errors
/// Returns an error if the message would be more than `u32::MAX` bytes.
///
/// # Safety
/// The `bytes` must be a valid message, & the `value` must be valid for the type of the field.
pub unsafe fn set_field_value_unchecked(
    bytes: &mut Vec<u8>,
    tag: u16,
    value: Option<&[u8]>,
) -> Result<(), DecodeError> {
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
/// Returns an error if the message would be more than `u32::MAX` bytes.
///
/// # Safety
/// The `bytes` must be a valid message without the field.
/// The `index` must be where the `tag` is in the order of the tags.
unsafe fn add_field_unchecked(
    bytes: &mut Vec<u8>,
    index: usize,
    tag: u16,
    value: &[u8],
) -> Result<(), DecodeError> {
    let count: usize = unsafe { MessageRef::new_unchecked(bytes.as_slice()) }.len();
    if count == 0 {
        check_struct_len(MessageRef::header_size(1) + value.len())?;
        bytes.extend_from_slice(&1u16.to_le_bytes());
        bytes.extend_from_slice(&tag.to_le_bytes());
        bytes.extend_from_slice(value);
        return Ok(());
    }
    let old_len: usize = bytes.len();
    let added: usize = MessageRef::TAG_SIZE + MessageRef::END_SIZE;
    let new_len: usize = check_struct_len(old_len + added + value.len())?;
    let ends: usize = MessageRef::ends_offset(count);
    let values: usize = MessageRef::header_size(count);
    let old_end = |bytes: &[u8], field: usize| -> usize {
        if field + 1 < count {
            unsafe { decode_u32_unchecked(bytes, ends + MessageRef::END_SIZE * field) as usize }
        } else {
            old_len - ends
        }
    };
    let start: usize = if index == 0 {
        values - ends
    } else {
        old_end(bytes, index - 1)
    };
    let at: usize = ends + start;

    bytes.resize(new_len, 0);
    bytes.copy_within(at..old_len, at + added + value.len());
    bytes[at + added..at + added + value.len()].copy_from_slice(value);
    bytes.copy_within(values..at, values + added);

    // each new end is a tag later than it was, so the ends are written from the last, before
    // the old end each one is written from is written over
    let shift: usize = MessageRef::END_SIZE;
    for field in (0..count).rev() {
        let end: usize = match field.cmp(&index) {
            Ordering::Less => old_end(bytes, field) + shift,
            Ordering::Equal => start + shift + value.len(),
            Ordering::Greater => old_end(bytes, field - 1) + shift + value.len(),
        };
        let offset: usize = ends + MessageRef::TAG_SIZE + MessageRef::END_SIZE * field;
        unsafe { encode_u32_unchecked(end as u32, bytes, offset) };
    }

    let tags: usize = MessageRef::TAG_SIZE;
    let tag_offset: usize = tags + MessageRef::TAG_SIZE * index;
    bytes.copy_within(tag_offset..ends, tag_offset + MessageRef::TAG_SIZE);
    unsafe { encode_u16_unchecked(tag, bytes, tag_offset) };
    unsafe { encode_u16_unchecked((count + 1) as u16, bytes, 0) };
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
    let old_len: usize = bytes.len();
    let removed: usize = MessageRef::TAG_SIZE + MessageRef::END_SIZE;
    let ends: usize = MessageRef::ends_offset(count);
    let values: usize = MessageRef::header_size(count);
    let old_end = |bytes: &[u8], field: usize| -> usize {
        if field + 1 < count {
            unsafe { decode_u32_unchecked(bytes, ends + MessageRef::END_SIZE * field) as usize }
        } else {
            old_len - ends
        }
    };
    let start: usize = if index == 0 {
        values - ends
    } else {
        old_end(bytes, index - 1)
    };
    let len: usize = old_end(bytes, index) - start;
    let (from, to): (usize, usize) = (ends + start, ends + start + len);

    let tag_offset: usize = MessageRef::TAG_SIZE + MessageRef::TAG_SIZE * index;
    bytes.copy_within(tag_offset + MessageRef::TAG_SIZE..ends, tag_offset);

    // each new end is a tag earlier than it was, so the ends are written from the first, before
    // the old end each one is written from is written over
    let shift: usize = MessageRef::END_SIZE;
    for field in 0..count - 2 {
        let old: usize = if field < index { field } else { field + 1 };
        let end: usize = if old > index {
            old_end(bytes, old) - shift - len
        } else {
            old_end(bytes, old) - shift
        };
        let offset: usize = ends - MessageRef::TAG_SIZE + MessageRef::END_SIZE * field;
        unsafe { encode_u32_unchecked(end as u32, bytes, offset) };
    }

    bytes.copy_within(values..from, values - removed);
    bytes.copy_within(to..old_len, from - removed);
    unsafe { encode_u16_unchecked((count - 1) as u16, bytes, 0) };
    bytes.truncate(old_len - removed - len);
}
