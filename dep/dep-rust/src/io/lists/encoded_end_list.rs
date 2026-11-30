use crate::DecodeError;
use std::ops::Range;

/// The list of ends of variable-size elements, which is stored before the elements.
///
/// # Note
/// - There is an end for each element except the last, which ends where the elements end.
/// - Each end is a little-endian `u32`, which counts from the start of the end list.
#[derive(Copy, Clone, Ord, PartialOrd, Eq, PartialEq, Hash, Debug, Default)]
pub struct EncodedEndList<'a> {
    ends: &'a [u8],
}

impl EncodedEndList<'_> {
    //! Constants

    /// The size of an end.
    pub const END_SIZE: usize = 4;
}

impl EncodedEndList<'_> {
    //! Validation

    /// Validates the end list of the `count` of elements at the start of the `bytes`.
    ///
    /// # Note
    /// - Each end is at or after the end before it, so an element can be empty.
    /// - The first end is at or after the end of the end list.
    /// - The last end is at most the length of the `bytes`.
    /// - The last element ends at the length of the `bytes`, so the length is at most `u32::MAX`.
    /// - Every end is at most `u32::MAX` too.
    ///
    /// # Errors
    /// - The `bytes` are shorter than the end list, or longer than `u32::MAX`.
    /// - An end is before the start of its element, or past the end of the `bytes`.
    #[inline]
    pub const fn validate(bytes: &[u8], count: usize) -> Result<(), DecodeError> {
        let size: usize = Self::size(count);
        if bytes.len() < size {
            return Err(DecodeError::TooShort {
                expected: size,
                actual: bytes.len(),
            });
        }
        if bytes.len() > u32::MAX as usize {
            return Err(DecodeError::TooLong {
                expected: u32::MAX as usize,
                actual: bytes.len(),
            });
        }
        let mut start: usize = size;
        let mut offset: usize = 0;
        while offset < size {
            let end: usize = u32::from_le_bytes([
                bytes[offset],
                bytes[offset + 1],
                bytes[offset + 2],
                bytes[offset + 3],
            ]) as usize;
            if end < start || end > bytes.len() {
                return Err(DecodeError::InvalidEnd);
            }
            start = end;
            offset += Self::END_SIZE;
        }
        Ok(())
    }

    /// Gets the size of the end list of the `count` of elements.
    ///
    /// # Note
    /// - No element & one element both have no ends.
    #[inline]
    #[must_use]
    const fn size(count: usize) -> usize {
        Self::END_SIZE * count.saturating_sub(1)
    }
}

impl<'a> EncodedEndList<'a> {
    //! Construction

    /// Creates a new [EncodedEndList] of the `count` of elements at the start of the `bytes`.
    ///
    /// # Errors
    /// Returns an error if the end list isn't valid. (see [EncodedEndList::validate])
    #[inline]
    pub const fn new(bytes: &'a [u8], count: usize) -> Result<Self, DecodeError> {
        if let Err(error) = Self::validate(bytes, count) {
            return Err(error);
        }
        Ok(unsafe { Self::new_unchecked(bytes, count) })
    }

    /// Creates a new [EncodedEndList] of the `count` of elements at the start of the `bytes`.
    ///
    /// # Note
    /// - The end list isn't validated.
    ///
    /// # Safety
    /// The end list must be valid. (see [EncodedEndList::validate])
    #[inline]
    #[must_use]
    pub const unsafe fn new_unchecked(bytes: &'a [u8], count: usize) -> Self {
        let size: usize = Self::size(count);
        debug_assert!(size <= bytes.len());

        Self {
            ends: unsafe { std::slice::from_raw_parts(bytes.as_ptr(), size) },
        }
    }
}

impl EncodedEndList<'_> {
    //! Ends

    /// Gets the number of elements, which is one more than the number of ends.
    ///
    /// # Note
    /// - An end list of no element has no ends, like one of one element, so its count is one.
    #[inline]
    #[must_use]
    pub const fn count(&self) -> usize {
        self.ends.len() / Self::END_SIZE + 1
    }

    /// Gets the end of the element at the `index`.
    ///
    /// Returns `None` when the `index` is not less than the count.
    ///
    /// # Note
    /// - The `len` is the length of the bytes of the end list.
    /// - The last element has no end in the list, so it ends at the `len`.
    #[inline]
    #[must_use]
    pub const fn end(&self, index: usize, len: usize) -> Option<usize> {
        if index < self.count() {
            Some(unsafe { self.end_unchecked(index, len) })
        } else {
            None
        }
    }

    /// Gets the end of the element at the `index`, without checking the `index`.
    ///
    /// # Note
    /// - The `len` is the length of the bytes of the end list.
    /// - The last element has no end in the list, so it ends at the `len`.
    ///
    /// # Safety
    /// The `index` must be less than the count.
    #[inline]
    #[must_use]
    pub const unsafe fn end_unchecked(&self, index: usize, len: usize) -> usize {
        debug_assert!(index < self.count());

        if index + 1 == self.count() {
            return len;
        }
        let offset: usize = Self::END_SIZE * index;
        (unsafe { u32::from_le_bytes(*self.ends.as_ptr().add(offset).cast::<[u8; 4]>()) }) as usize
    }

    /// Gets the range of the element at the `index` in the bytes of the end list.
    ///
    /// Returns `None` when the `index` is not less than the count.
    ///
    /// # Note
    /// - The `len` is the length of the bytes of the end list.
    /// - The range is only within the bytes when the end list was validated with the `len`.
    #[inline]
    #[must_use]
    pub const fn range(&self, index: usize, len: usize) -> Option<Range<usize>> {
        if index < self.count() {
            Some(unsafe { self.range_unchecked(index, len) })
        } else {
            None
        }
    }

    /// Gets the range of the element at the `index`, without checking the `index`.
    ///
    /// # Note
    /// - The `len` is the length of the bytes of the end list.
    /// - The range is only within the bytes when the end list was validated with the `len`.
    ///
    /// # Safety
    /// The `index` must be less than the count.
    #[inline]
    #[must_use]
    pub const unsafe fn range_unchecked(&self, index: usize, len: usize) -> Range<usize> {
        let start: usize = if index == 0 {
            self.ends.len()
        } else {
            unsafe { self.end_unchecked(index - 1, len) }
        };
        start..unsafe { self.end_unchecked(index, len) }
    }

    /// Gets the element at the `index` of the `bytes` of the end list.
    ///
    /// Returns `None` when the `index` is not less than the count.
    ///
    /// # Note
    /// - The element is only right when the end list was validated with the `bytes`.
    #[inline]
    #[must_use]
    pub fn element<'b>(&self, bytes: &'b [u8], index: usize) -> Option<&'b [u8]> {
        bytes.get(self.range(index, bytes.len())?)
    }

    /// Gets the element at the `index` of the `bytes` of the end list, without checking the index.
    ///
    /// # Safety
    /// - The `index` must be less than the count.
    /// - The `bytes` must be the ones the end list was validated with.
    #[inline]
    #[must_use]
    pub unsafe fn element_unchecked<'b>(&self, bytes: &'b [u8], index: usize) -> &'b [u8] {
        unsafe { bytes.get_unchecked(self.range_unchecked(index, bytes.len())) }
    }
}
