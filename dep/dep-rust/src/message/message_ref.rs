use crate::Error;
use crate::io::Element;
use crate::io::EncodedEndList;
use crate::message::{FieldRef, MessageIter};
use crate::support::{MessageValidator, decode_u16_unchecked, read_tail_unchecked};
use std::cmp::Ordering;

/// An encoded message, as the tag number & the bytes of each of its fields.
///
/// # Note
/// - A message is the count of its fields, their tags, the ends & then the values.
/// - The ends are of each value except the last.
/// - A message without fields is no bytes.
/// - The tags are strictly increasing, so a field is found by a binary search.
/// - The types of the fields aren't known here, so a value is only its bytes.
/// - A message has one encoding, so two messages are equal when their bytes are.
#[must_use]
#[derive(Copy, Clone, Eq, PartialEq, Hash, Debug)]
pub struct MessageRef<'a> {
    bytes: &'a [u8],
}

impl MessageRef<'_> {
    //! Layout

    /// The size of the count & of each tag.
    pub(crate) const TAG_SIZE: usize = 2;

    /// The size of each end.
    pub(crate) const END_SIZE: usize = EncodedEndList::END_SIZE;

    /// Gets the offset of the ends of a message with the `count` of fields.
    pub(crate) const fn ends_offset(count: usize) -> usize {
        Self::TAG_SIZE + Self::TAG_SIZE * count
    }

    /// Gets the size of the count, the tags & the ends of a message with the `count` of fields.
    ///
    /// # Note
    /// - The size is where the values of the message start.
    pub(crate) const fn header_size(count: usize) -> usize {
        debug_assert!(count > 0);

        Self::ends_offset(count) + Self::END_SIZE * (count - 1)
    }
}

impl MessageRef<'_> {
    //! Validation

    /// Validates the count, the tags & the ends of the `bytes` of a message.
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

impl<'a> MessageRef<'a> {
    //! Fields

    /// Gets the number of fields.
    #[inline]
    #[must_use]
    pub fn len(&self) -> usize {
        if self.bytes.is_empty() {
            0
        } else {
            usize::from(unsafe { decode_u16_unchecked(self.bytes, 0) })
        }
    }

    /// Checks if the message has no fields.
    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.bytes.is_empty()
    }

    /// Gets the tag number of the field at the `index`.
    ///
    /// # Safety
    /// The `index` must be less than the number of fields.
    #[inline]
    unsafe fn tag_unchecked(&self, index: usize) -> u16 {
        debug_assert!(index < self.len());

        unsafe { decode_u16_unchecked(self.bytes, Self::TAG_SIZE * (index + 1)) }
    }

    /// Gets the field at the `index`, in the order of the tag numbers.
    ///
    /// # Safety
    /// The `index` must be less than the number of fields.
    #[inline]
    pub unsafe fn get_unchecked(&self, index: usize) -> FieldRef<'a> {
        debug_assert!(index < self.len());

        let count: usize = self.len();
        let value: &'a [u8] =
            unsafe { read_tail_unchecked(self.bytes, Self::ends_offset(count), count - 1, index) };
        FieldRef::new(unsafe { self.tag_unchecked(index) }, value)
    }

    /// Gets the index of the field with the `tag`.
    ///
    /// # Note
    /// - The index of a field the message doesn't have is where the field would be.
    pub(crate) fn search(&self, tag: u16) -> Result<usize, usize> {
        let (mut low, mut high): (usize, usize) = (0, self.len());
        while low < high {
            let middle: usize = low + (high - low) / 2;
            match unsafe { self.tag_unchecked(middle) }.cmp(&tag) {
                Ordering::Less => low = middle + 1,
                Ordering::Greater => high = middle,
                Ordering::Equal => return Ok(middle),
            }
        }
        Err(low)
    }

    /// Gets the field with the `tag`, by a binary search.
    #[inline]
    #[must_use]
    pub fn field(&self, tag: u16) -> Option<FieldRef<'a>> {
        let (mut low, mut high): (usize, usize) = (0, self.len());
        while low < high {
            let middle: usize = low + (high - low) / 2;
            match unsafe { self.tag_unchecked(middle) }.cmp(&tag) {
                Ordering::Less => low = middle + 1,
                Ordering::Greater => high = middle,
                Ordering::Equal => return Some(unsafe { self.get_unchecked(middle) }),
            }
        }
        None
    }

    /// Gets the field with the `tag`, by a binary search that starts at the `index`.
    ///
    /// # Note
    /// - The `index` is the number of fields of the type with a smaller tag number.
    /// - The field is at the `index` when the message has just those fields before it.
    /// - A field of a message that has all its fields is found without a search.
    /// - The function is always inlined & reads the value in one place.
    /// - A getter is only the test at the `index`, the search & one read.
    #[inline(always)]
    #[must_use]
    pub(crate) fn field_near(&self, tag: u16, index: usize) -> Option<FieldRef<'a>> {
        let count: usize = self.len();
        let start: usize = index.min(count.checked_sub(1)?);
        let probe: u16 = unsafe { self.tag_unchecked(start) };
        let index: usize = if probe == tag {
            start
        } else {
            let (mut low, mut high): (usize, usize) = if probe < tag {
                (start + 1, count)
            } else {
                (0, start)
            };
            loop {
                if low >= high {
                    return None;
                }
                let middle: usize = low + (high - low) / 2;
                let probe: u16 = unsafe { self.tag_unchecked(middle) };
                if probe == tag {
                    break middle;
                } else if probe < tag {
                    low = middle + 1;
                } else {
                    high = middle;
                }
            }
        };
        Some(unsafe { self.get_unchecked(index) })
    }

    /// Reads the field with the `tag` as the type `T`, if the message has the field.
    ///
    /// # Note
    /// - The search for the field starts at the `index`.
    ///
    /// # Safety
    /// The value of the field must be a valid `T`.
    #[inline]
    #[must_use]
    pub unsafe fn read_unchecked<T>(&self, tag: u16, index: usize) -> Option<T::Ref<'a>>
    where
        T: Element,
    {
        self.field_near(tag, index)
            .map(|field: FieldRef<'a>| unsafe { field.read_unchecked::<T>() })
    }

    /// Decodes the field with the `tag` as the type `T`, if the message has the field.
    ///
    /// # Note
    /// - The search for the field starts at the `index`.
    ///
    /// # Safety
    /// The value of the field must be a valid `T`.
    #[inline]
    #[must_use]
    pub unsafe fn decode_unchecked<T>(&self, tag: u16, index: usize) -> Option<T>
    where
        T: Element,
    {
        self.field_near(tag, index)
            .map(|field: FieldRef<'a>| unsafe { field.decode_unchecked::<T>() })
    }

    /// Decodes the field with the `tag` as the type `T` into a `Box`, if the message has it.
    ///
    /// # Note
    /// - The search for the field starts at the `index`.
    ///
    /// # Safety
    /// The value of the field must be a valid `T`.
    #[inline]
    #[must_use]
    pub unsafe fn decode_boxed_unchecked<T>(&self, tag: u16, index: usize) -> Option<Box<T>>
    where
        T: Element,
    {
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
