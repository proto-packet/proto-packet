use crate::io::Element;
use crate::message::{FieldRef, MessageRef};
use crate::support::{decode_u16_unchecked, decode_u32_unchecked};
use crate::types::Enum;
use alloc::boxed::Box;
use core::hint::select_unpredictable;
use core::num::NonZeroU16;

/// A walk over the fields with bits of an encoded message, in the order of their tag numbers.
///
/// # Note
/// - The walk keeps the index and the start of the next field the message has.
/// - So a field is found without counting the bits below it.
/// - A field the message doesn't have moves the walk nowhere.
/// - The end of each field is read whether the message has the field or not.
/// - So the walk moves to the next field without a branch on the fields a message has.
#[must_use]
#[derive(Copy, Clone, Debug)]
pub struct MessageWalk<'a> {
    bytes: &'a [u8],
    bits: u64,
    ends: usize,
    last: usize,
    index: usize,
    start: usize,
}

impl<'a> MessageWalk<'a> {
    //! Construction

    /// Creates a new walk of the `message`, if the `known` bits have each bit of the message.
    ///
    /// # Note
    /// - A field the walk doesn't know would move the index of the fields after it.
    /// - Such a field is from a type that has fields the decoding type doesn't, which is rare.
    /// - An empty message has no walk, since it has no bits.
    ///
    /// # Safety
    /// The `message` must be a valid encoding.
    #[inline(always)]
    pub unsafe fn new(message: MessageRef<'a>, known: u64) -> Option<Self> {
        if message.is_empty() {
            return None;
        }
        let bits: u64 = unsafe { message.bits_unchecked() };
        if bits & !known != 0 {
            return None;
        }
        let high: usize = unsafe { message.high_len_unchecked() };
        let count: usize = bits.count_ones() as usize + high;
        Some(Self {
            bytes: message.as_bytes(),
            bits,
            ends: MessageRef::ends_offset(high),
            last: count - 1,
            index: 0,
            start: MessageRef::header_size(count, high),
        })
    }
}

impl MessageWalk<'_> {
    //! Steps

    /// The largest size of a value that is read whether the message has its field or not.
    ///
    /// # Note
    /// - Every message that isn't empty is at least this size.
    /// - Its header has the count of high tags and the bits.
    const MAX_READ_SIZE: usize = MessageRef::HIGH_TAGS_OFFSET;

    /// Checks if the message has the field with the `tag`.
    ///
    /// # Safety
    /// The `tag` must be a bit, and not 0.
    #[inline(always)]
    unsafe fn has(&self, tag: u16) -> bool {
        self.bits & unsafe { MessageRef::tag_bit(tag) } != 0
    }

    /// Gets the end of the next field the message has.
    ///
    /// # Note
    /// - The end of the last field is the end of the message.
    /// - The end is read from a place clamped into the bytes.
    /// - So the end is nonsense when every field was walked.
    #[inline(always)]
    fn end(&self) -> usize {
        let len: usize = self.bytes.len();
        let offset: usize =
            (self.ends + MessageRef::END_SIZE * self.index).min(len - MessageRef::END_SIZE);
        let end: usize = self
            .ends
            .wrapping_add(unsafe { decode_u32_unchecked(self.bytes, offset) } as usize);
        select_unpredictable(self.index == self.last, len, end)
    }

    /// Gets the offset of a value of the `size` that is read whether the message has it or not.
    ///
    /// # Note
    /// - The offset is clamped into the bytes.
    /// - So the value is nonsense when the message doesn't have the field.
    #[inline(always)]
    const fn read_offset(&self, size: usize) -> usize {
        debug_assert!(size <= Self::MAX_READ_SIZE);

        let last: usize = self.bytes.len() - size;
        if self.start < last { self.start } else { last }
    }

    /// Moves the walk past the field that ends at the `end`, if the message `has` it.
    #[inline(always)]
    fn step(&mut self, has: bool, end: usize) {
        self.start = select_unpredictable(has, end, self.start);
        self.index += usize::from(has);
    }
}

impl MessageWalk<'_> {
    //! Decoding

    /// Decodes the field with the `tag` as the type `T`, if the message has it.
    ///
    /// # Safety
    /// - The `tag` must be a bit, and more than the tag of each field walked before.
    /// - The value of the field must be a valid `T`.
    #[inline(always)]
    pub unsafe fn decode_unchecked<T>(&mut self, tag: u16) -> Option<T>
    where
        T: Element,
    {
        let has: bool = unsafe { self.has(tag) };
        let (start, end): (usize, usize) = (self.start, self.end());
        self.step(has, end);
        if has {
            let value: &[u8] = unsafe { self.bytes.get_unchecked(start..end) };
            Some(unsafe { FieldRef::new(tag, value).decode_unchecked::<T>() })
        } else {
            None
        }
    }

    /// Decodes the field with the `tag` as the type `T` into a `Box`, if the message has it.
    ///
    /// # Safety
    /// - The `tag` must be a bit, and more than the tag of each field walked before.
    /// - The value of the field must be a valid `T`.
    #[inline(always)]
    pub unsafe fn decode_boxed_unchecked<T>(&mut self, tag: u16) -> Option<Box<T>>
    where
        T: Element,
    {
        let has: bool = unsafe { self.has(tag) };
        let (start, end): (usize, usize) = (self.start, self.end());
        self.step(has, end);
        if has {
            let value: &[u8] = unsafe { self.bytes.get_unchecked(start..end) };
            Some(unsafe { FieldRef::new(tag, value).decode_boxed_unchecked::<T>() })
        } else {
            None
        }
    }

    /// Decodes the field with the `tag` as the number `T`, if the message has it, with no branch.
    ///
    /// # Note
    /// - The value is read whether the message has the field or not.
    ///
    /// # Safety
    /// - The `tag` must be a bit, and more than the tag of each field walked before.
    /// - The value of the field must be a valid `T`.
    /// - Any bytes of the size of a `T` must be a valid `T`, and the size must be at most 10.
    #[inline(always)]
    pub unsafe fn decode_number_unchecked<T>(&mut self, tag: u16) -> Option<T>
    where
        T: Element,
    {
        let size: usize = const {
            match T::SIZE {
                Some(size) if size > 0 && size <= Self::MAX_READ_SIZE => size,
                _ => panic!("the size of a number must be from 1 to 10"),
            }
        };
        let has: bool = unsafe { self.has(tag) };
        let offset: usize = self.read_offset(size);
        let bytes: &[u8] = unsafe { self.bytes.get_unchecked(offset..offset + size) };
        let value: T = T::decode_element(unsafe { T::read_element_unchecked(bytes) });
        let end: usize = self.end();
        self.step(has, end);
        has.then_some(value)
    }

    /// Decodes the field with the `tag` as the enum `T`, if the message has it, with no branch.
    ///
    /// # Note
    /// - The tag number is read whether the message has the field or not.
    /// - The tag number of a field the message doesn't have is replaced by 1.
    /// - A tag number is never 0, and what is read in its place can be.
    ///
    /// # Safety
    /// - The `tag` must be a bit, and more than the tag of each field walked before.
    /// - The value of the field must be a valid `T`.
    #[inline(always)]
    pub unsafe fn decode_enum_unchecked<T>(&mut self, tag: u16) -> Option<T>
    where
        T: Enum,
    {
        let has: bool = unsafe { self.has(tag) };
        let offset: usize = self.read_offset(size_of::<u16>());
        let tag_number: u16 = unsafe { decode_u16_unchecked(self.bytes, offset) };
        let tag_number: u16 = select_unpredictable(has, tag_number, 1);
        let value: T = T::from_tag_number(unsafe { NonZeroU16::new_unchecked(tag_number) });
        let end: usize = self.end();
        self.step(has, end);
        has.then_some(value)
    }
}
