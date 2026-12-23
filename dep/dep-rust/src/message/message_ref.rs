use crate::Error;
use crate::io::Element;
use crate::io::EncodedEndList;
use crate::message::{FieldRef, MessageIter};
use crate::support::{
    MessageValidator, decode_u16_unchecked, decode_u32_unchecked, decode_u64_unchecked,
    read_tail_unchecked,
};
use alloc::boxed::Box;
use core::cmp::Ordering;
use core::hint::select_unpredictable;

/// An encoded message, as the tag number and the bytes of each of its fields.
///
/// # Note
/// - A message is the count of its high tags, its bits, its high tags, the ends and then the
///   values.
/// - A tag from 1 to 64 is a bit, and a high tag is one above 64.
/// - The ends are of each value except the last.
/// - A message without fields is no bytes.
/// - The fields are in the order of their tags, with the high tags after the bits.
/// - So a field with a bit is found by counting the bits below it.
/// - The high tags are strictly increasing, so a field with a high tag is found by a binary search.
/// - The types of the fields aren't known here, so a value is only its bytes.
/// - A message has one encoding, so two messages are equal when their bytes are.
#[must_use]
#[derive(Copy, Clone, Eq, PartialEq, Ord, PartialOrd, Hash, Debug, Default)]
pub struct MessageRef<'a> {
    bytes: &'a [u8],
}

impl MessageRef<'_> {
    //! Layout

    /// The size of the count of high tags and of each high tag.
    pub(crate) const TAG_SIZE: usize = 2;

    /// The size of the bits.
    pub(crate) const BITS_SIZE: usize = 8;

    /// The largest tag number that is a bit.
    pub(crate) const BIT_TAGS: u16 = 64;

    /// The offset of the bits.
    pub(crate) const BITS_OFFSET: usize = Self::TAG_SIZE;

    /// The offset of the high tags.
    pub(crate) const HIGH_TAGS_OFFSET: usize = Self::BITS_OFFSET + Self::BITS_SIZE;

    /// The size of each end.
    pub(crate) const END_SIZE: usize = EncodedEndList::END_SIZE;

    /// Gets the offset of the ends of a message with the `high` count of high tags.
    pub(crate) const fn ends_offset(high: usize) -> usize {
        Self::HIGH_TAGS_OFFSET + Self::TAG_SIZE * high
    }

    /// Gets the size of the header of a message with the `count` of fields and `high` high tags.
    ///
    /// # Note
    /// - The header is the count of high tags, the bits, the high tags and the ends.
    /// - The size is where the values of the message start.
    pub(crate) const fn header_size(count: usize, high: usize) -> usize {
        debug_assert!(count > 0 && high <= count);

        Self::ends_offset(high) + Self::END_SIZE * (count - 1)
    }

    /// Checks if the `tag` is a bit.
    pub(crate) const fn is_bit_tag(tag: u16) -> bool {
        tag <= Self::BIT_TAGS
    }

    /// Gets the bit of the `tag`.
    ///
    /// # Safety
    /// The `tag` must be a bit, and not 0.
    pub(crate) const unsafe fn tag_bit(tag: u16) -> u64 {
        debug_assert!(tag != 0 && Self::is_bit_tag(tag));

        1 << (tag - 1)
    }
}

impl MessageRef<'_> {
    //! Validation

    /// Validates the header of the `bytes` of a message.
    ///
    /// # Note
    /// - The values aren't validated, since their types aren't known here.
    ///
    /// # Errors
    /// Returns an error if the `bytes` are not a valid encoding.
    #[inline]
    pub fn validate(bytes: &[u8]) -> Result<(), Error> {
        let mut validator: MessageValidator<'_> = MessageValidator::new(bytes)?;
        while validator.next_field()?.is_some() {}
        Ok(())
    }
}

impl<'a> MessageRef<'a> {
    //! Construction

    /// Creates a new ref with the `bytes`.
    ///
    /// # Errors
    /// Returns an error if the `bytes` are not a valid encoding.
    #[inline]
    pub fn new(bytes: &'a [u8]) -> Result<Self, Error> {
        Self::validate(bytes)?;
        Ok(Self { bytes })
    }

    /// Creates a new ref with the `bytes`, without validating them.
    ///
    /// # Safety
    /// The `bytes` must be a valid encoding.
    pub const unsafe fn new_unchecked(bytes: &'a [u8]) -> Self {
        Self { bytes }
    }
}

impl<'a> MessageRef<'a> {
    //! Conversions

    /// Gets the encoded bytes.
    #[must_use]
    pub const fn as_bytes(&self) -> &'a [u8] {
        self.bytes
    }
}

impl AsRef<[u8]> for MessageRef<'_> {
    #[inline]
    fn as_ref(&self) -> &[u8] {
        self.bytes
    }
}

impl<'a> MessageRef<'a> {
    //! Header

    /// Gets the count of high tags.
    ///
    /// # Safety
    /// The message must not be empty.
    #[inline(always)]
    pub(crate) unsafe fn high_len_unchecked(&self) -> usize {
        debug_assert!(!self.is_empty());

        usize::from(unsafe { decode_u16_unchecked(self.bytes, 0) })
    }

    /// Gets the bits.
    ///
    /// # Safety
    /// The message must not be empty.
    #[inline(always)]
    pub(crate) unsafe fn bits_unchecked(&self) -> u64 {
        debug_assert!(!self.is_empty());

        unsafe { decode_u64_unchecked(self.bytes, Self::BITS_OFFSET) }
    }

    /// Gets the high tag at the `index` of the high tags.
    ///
    /// # Safety
    /// The `index` must be less than the count of high tags.
    #[inline(always)]
    pub(crate) unsafe fn high_tag_unchecked(&self, index: usize) -> u16 {
        debug_assert!(index < unsafe { self.high_len_unchecked() });

        let offset: usize = Self::HIGH_TAGS_OFFSET + Self::TAG_SIZE * index;
        unsafe { decode_u16_unchecked(self.bytes, offset) }
    }

    /// Gets the value of the field at the `index`.
    ///
    /// # Safety
    /// - The `count` must be the number of fields, and the `high` must be the count of high tags.
    /// - The `index` must be less than the `count`.
    #[inline(always)]
    pub(crate) unsafe fn value_unchecked(
        &self,
        index: usize,
        count: usize,
        high: usize,
    ) -> &'a [u8] {
        debug_assert!(index < count && count == self.len());

        unsafe { read_tail_unchecked(self.bytes, Self::ends_offset(high), count - 1, index) }
    }

    /// Gets the field with the `tag`, which is a bit, of a message with the `bits` and `high` tags.
    ///
    /// # Note
    /// - The index of the field is the count of the bits below it.
    /// - The field is the last one when there is no bit above it and no high tag.
    /// - So all the bits are only counted for the start of the first field.
    ///
    /// # Safety
    /// - The `tag` must be a bit, and not 0.
    /// - The `bits` and the `high` count must be those of the message.
    #[inline(always)]
    unsafe fn bit_field_unchecked(&self, tag: u16, bits: u64, high: usize) -> Option<FieldRef<'a>> {
        let bit: u64 = unsafe { Self::tag_bit(tag) };
        if bits & bit == 0 {
            return None;
        }
        let ends: usize = Self::ends_offset(high);
        let below: u64 = bits & (bit - 1);
        let index: usize = below.count_ones() as usize;
        let start: usize = if below == 0 {
            Self::header_size(bits.count_ones() as usize + high, high)
        } else {
            let offset: usize = ends + Self::END_SIZE * (index - 1);
            ends + unsafe { decode_u32_unchecked(self.bytes, offset) } as usize
        };
        let end: usize = if high == 0 && bits & !(bit | (bit - 1)) == 0 {
            self.bytes.len()
        } else {
            let offset: usize = ends + Self::END_SIZE * index;
            ends + unsafe { decode_u32_unchecked(self.bytes, offset) } as usize
        };
        let value: &'a [u8] = unsafe { self.bytes.get_unchecked(start..end) };
        Some(FieldRef::new(tag, value))
    }
}

impl<'a> MessageRef<'a> {
    //! Fields

    /// Gets the number of fields.
    #[inline]
    #[must_use]
    pub fn len(&self) -> usize {
        if self.bytes.is_empty() {
            0
        } else {
            let bits: u64 = unsafe { self.bits_unchecked() };
            bits.count_ones() as usize + unsafe { self.high_len_unchecked() }
        }
    }

    /// Checks if the message has no fields.
    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.bytes.is_empty()
    }

    /// Gets the tag number of the field at the `index`.
    ///
    /// # Note
    /// - The tag of a bit is found by clearing the bits before it, one at a time.
    ///
    /// # Safety
    /// The `index` must be less than the number of fields.
    #[inline]
    unsafe fn tag_unchecked(&self, index: usize) -> u16 {
        debug_assert!(index < self.len());

        let mut bits: u64 = unsafe { self.bits_unchecked() };
        let low: usize = bits.count_ones() as usize;
        if index < low {
            for _ in 0..index {
                bits &= bits - 1;
            }
            bits.trailing_zeros() as u16 + 1
        } else {
            unsafe { self.high_tag_unchecked(index - low) }
        }
    }

    /// Gets the field at the `index`, in the order of the tag numbers.
    #[inline]
    #[must_use]
    pub fn get(&self, index: usize) -> Option<FieldRef<'a>> {
        if index < self.len() {
            Some(unsafe { self.get_unchecked(index) })
        } else {
            None
        }
    }

    /// Gets the field at the `index`, in the order of the tag numbers.
    ///
    /// # Safety
    /// The `index` must be less than the number of fields.
    #[inline]
    pub unsafe fn get_unchecked(&self, index: usize) -> FieldRef<'a> {
        debug_assert!(index < self.len());

        let high: usize = unsafe { self.high_len_unchecked() };
        let value: &'a [u8] = unsafe { self.value_unchecked(index, self.len(), high) };
        FieldRef::new(unsafe { self.tag_unchecked(index) }, value)
    }

    /// Gets the index of the field with the `tag`.
    ///
    /// # Note
    /// - The index of a field the message doesn't have is where the field would be.
    pub(crate) fn search(&self, tag: u16) -> Result<usize, usize> {
        if self.is_empty() || tag == 0 {
            return Err(0);
        }
        let bits: u64 = unsafe { self.bits_unchecked() };
        if Self::is_bit_tag(tag) {
            let bit: u64 = unsafe { Self::tag_bit(tag) };
            let index: usize = (bits & (bit - 1)).count_ones() as usize;
            if bits & bit == 0 {
                Err(index)
            } else {
                Ok(index)
            }
        } else {
            let low: usize = bits.count_ones() as usize;
            let high: usize = unsafe { self.high_len_unchecked() };
            self.search_between(tag, 0, high)
                .map(|index: usize| low + index)
                .map_err(|index: usize| low + index)
        }
    }

    /// Gets the field with the `tag`.
    ///
    /// # Note
    /// - A field with a high tag is found by a binary search.
    #[inline]
    #[must_use]
    pub fn field(&self, tag: u16) -> Option<FieldRef<'a>> {
        let index: usize = self.search(tag).ok()?;
        let high: usize = unsafe { self.high_len_unchecked() };
        let value: &'a [u8] = unsafe { self.value_unchecked(index, self.len(), high) };
        Some(FieldRef::new(tag, value))
    }

    /// Gets the field with the `tag`, by a binary search that starts at the `index`.
    ///
    /// # Note
    /// - A field with a bit is found by its bit, without the `index`.
    /// - The `index` is the number of high tags of the type that are less than the `tag`.
    /// - The field is at the `index` when the message has just those high tags before it.
    /// - The function is always inlined and reads the value in one place.
    /// - This is the search of a decode, which reads the fields in the order of their tags.
    /// - The branches of the search are predicted well there, since each field is near the last.
    #[inline(always)]
    #[must_use]
    pub(crate) fn field_near(&self, tag: u16, index: usize) -> Option<FieldRef<'a>> {
        debug_assert!(tag != 0);

        if self.is_empty() {
            return None;
        }
        let bits: u64 = unsafe { self.bits_unchecked() };
        let high: usize = unsafe { self.high_len_unchecked() };
        if Self::is_bit_tag(tag) {
            return unsafe { self.bit_field_unchecked(tag, bits, high) };
        }
        let start: usize = index.min(high.checked_sub(1)?);
        let index: usize = match unsafe { self.high_tag_unchecked(start) }.cmp(&tag) {
            Ordering::Equal => start,
            Ordering::Less => self.search_between(tag, start + 1, high).ok()?,
            Ordering::Greater => self.search_between(tag, 0, start).ok()?,
        };
        let low: usize = bits.count_ones() as usize;
        let value: &'a [u8] = unsafe { self.value_unchecked(low + index, low + high, high) };
        Some(FieldRef::new(tag, value))
    }

    /// Gets the index of the high `tag`, by a binary search of the high tags `low..high`.
    ///
    /// # Note
    /// - The index of a tag the message doesn't have is where the tag would be.
    #[inline(always)]
    fn search_between(&self, tag: u16, mut low: usize, mut high: usize) -> Result<usize, usize> {
        debug_assert!(self.is_empty() || high <= unsafe { self.high_len_unchecked() });

        while low < high {
            let middle: usize = low + (high - low) / 2;
            match unsafe { self.high_tag_unchecked(middle) }.cmp(&tag) {
                Ordering::Less => low = middle + 1,
                Ordering::Greater => high = middle,
                Ordering::Equal => return Ok(middle),
            }
        }
        Err(low)
    }

    /// Gets the field with the `tag`, by its bit or by a test of the high tag at the `index`.
    ///
    /// # Note
    /// - A field with a bit is found by counting the bits below it.
    /// - A field with a high tag is found by a test of the high tag at the `index`, then a search.
    /// - The `index` is the number of high tags of the type that are less than the `tag`.
    /// - A field of a message that has all its high tags is found by the test alone.
    /// - The tag is a constant where the function is inlined, so the other way is never compiled.
    /// - This is the search of a getter, which can read any field of any message.
    /// - The search has no branch on a tag, since such a branch is often predicted wrong there.
    #[inline(always)]
    #[must_use]
    fn field_branchless(&self, tag: u16, index: usize) -> Option<FieldRef<'a>> {
        debug_assert!(tag != 0);

        if self.is_empty() {
            return None;
        }
        let bits: u64 = unsafe { self.bits_unchecked() };
        let high: usize = unsafe { self.high_len_unchecked() };
        if Self::is_bit_tag(tag) {
            return unsafe { self.bit_field_unchecked(tag, bits, high) };
        }
        let start: usize = index.min(high.checked_sub(1)?);
        let index: usize = if unsafe { self.high_tag_unchecked(start) } == tag {
            start
        } else {
            unsafe { self.last_at_most(tag, high) }
        };
        if unsafe { self.high_tag_unchecked(index) } != tag {
            return None;
        }
        let low: usize = bits.count_ones() as usize;
        let value: &'a [u8] = unsafe { self.value_unchecked(low + index, low + high, high) };
        Some(FieldRef::new(tag, value))
    }

    /// Gets the index of the last high tag that is at most the `tag`, by a binary search.
    ///
    /// # Note
    /// - The index is 0 when every high tag is more than the `tag`.
    /// - Each step picks its half with a conditional move, so it has no branch on a tag.
    ///
    /// # Safety
    /// The `high` must be the count of high tags, which must not be 0.
    #[inline(always)]
    unsafe fn last_at_most(&self, tag: u16, high: usize) -> usize {
        debug_assert!(high != 0 && high == unsafe { self.high_len_unchecked() });

        let mut base: usize = 0;
        let mut size: usize = high;
        while size > 1 {
            let half: usize = size / 2;
            let middle: usize = base + half;
            let is_at_most: bool = unsafe { self.high_tag_unchecked(middle) } <= tag;
            base = select_unpredictable(is_at_most, middle, base);
            size -= half;
        }
        base
    }

    /// Reads the field with the `tag` as the type `T`, if the message has the field.
    ///
    /// # Note
    /// - The `index` is the number of high tags of the type that are less than the `tag`.
    ///
    /// # Safety
    /// - The `tag` must not be 0.
    /// - The value of the field must be a valid `T`.
    #[inline]
    #[must_use]
    pub unsafe fn read_unchecked<T>(&self, tag: u16, index: usize) -> Option<T::Ref<'a>>
    where
        T: Element,
    {
        debug_assert!(tag != 0);

        self.field_branchless(tag, index)
            .map(|field: FieldRef<'a>| unsafe { field.read_unchecked::<T>() })
    }

    /// Decodes the field with the `tag` as the type `T`, if the message has the field.
    ///
    /// # Note
    /// - The `index` is the number of high tags of the type that are less than the `tag`.
    ///
    /// # Safety
    /// - The `tag` must not be 0.
    /// - The value of the field must be a valid `T`.
    #[inline]
    #[must_use]
    pub unsafe fn decode_unchecked<T>(&self, tag: u16, index: usize) -> Option<T>
    where
        T: Element,
    {
        debug_assert!(tag != 0);

        self.field_near(tag, index)
            .map(|field: FieldRef<'a>| unsafe { field.decode_unchecked::<T>() })
    }

    /// Decodes the field with the `tag` as the type `T` into a `Box`, if the message has it.
    ///
    /// # Note
    /// - The `index` is the number of high tags of the type that are less than the `tag`.
    ///
    /// # Safety
    /// - The `tag` must not be 0.
    /// - The value of the field must be a valid `T`.
    #[inline]
    #[must_use]
    pub unsafe fn decode_boxed_unchecked<T>(&self, tag: u16, index: usize) -> Option<Box<T>>
    where
        T: Element,
    {
        debug_assert!(tag != 0);

        self.field_near(tag, index)
            .map(|field: FieldRef<'a>| unsafe { field.decode_boxed_unchecked::<T>() })
    }

    /// Gets an iterator of the fields, in the order of the tag numbers.
    pub fn iter(&self) -> MessageIter<'a> {
        MessageIter::new(*self)
    }
}

impl<'a> IntoIterator for MessageRef<'a> {
    type Item = FieldRef<'a>;
    type IntoIter = MessageIter<'a>;

    fn into_iter(self) -> MessageIter<'a> {
        self.iter()
    }
}
