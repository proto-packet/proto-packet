use crate::DecodeError;
use crate::io::Element;
use crate::io::{
    EncodedEndList, check_exact_len, check_unused_bits, check_utf8, decode_bool_bit_unchecked,
    is_within_levels,
};
use std::fmt::{Debug, Formatter};
use std::marker::PhantomData;

/// The layout of a count of elements that isn't stored with them.
///
/// # Note
/// - Arrays with fixed-size base elements are stored back to back.
/// - Arrays with single bit base elements are stored 8 bits to a byte.
///     - The least significant bit is first and unused bits are set to 0.
/// - Arrays with variable-size base elements are prefixed by an end list.
/// - An end list is back-to-back little-endian `u32` ends, one for each element but the last.
/// - An end list is an [EncodedEndList].
/// - The count is a value, since the count of a list or of map values comes from their bytes.
/// - An array has its count in its type. (see [EncodedArray](crate::io::EncodedArray))
/// - Elements of no size whose count is read from the bytes are prefixed by an end list too.
/// - So the count is bounded by the length of the bytes. (ex: a list of empty structs)
pub(crate) struct ArrayElements<'a, T> {
    bytes: &'a [u8],
    count: usize,
    is_counted: bool,
    base: PhantomData<T>,
}

impl<T> Copy for ArrayElements<'_, T> {}

impl<T> Clone for ArrayElements<'_, T> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<T> Debug for ArrayElements<'_, T> {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ArrayElements")
            .field("bytes", &self.bytes)
            .field("count", &self.count)
            .field("is_counted", &self.is_counted)
            .finish()
    }
}

impl<'a, T: Element> ArrayElements<'a, T> {
    //! Constants

    /// The bytes of a bit element that is 0, as the element is stored in a list.
    ///
    /// # Note
    /// - A `bool` is a bit in an array but a whole byte in a list.
    /// - An element is read from the bytes it has in a list, so a bit is read from one of these.
    const BIT_CLEAR: &'static [u8] = &[0];

    /// The bytes of a bit element that is 1, as the element is stored in a list.
    ///
    /// # Note
    /// - A `bool` is a bit in an array but a whole byte in a list.
    /// - An element is read from the bytes it has in a list, so a bit is read from one of these.
    const BIT_SET: &'static [u8] = &[1];
}

impl<'a, T: Element> ArrayElements<'a, T> {
    //! Construction

    /// Creates a new [ArrayElements] of the `count` of elements in the `bytes`.
    ///
    /// # Note
    /// - The count isn't read from the bytes. (ex: an array, or the values of a map)
    #[inline]
    pub(crate) const fn new(bytes: &'a [u8], count: usize) -> Self {
        Self {
            bytes,
            count,
            is_counted: false,
            base: PhantomData,
        }
    }

    /// Creates a new [ArrayElements] of the `count` of elements in the `bytes`.
    ///
    /// # Note
    /// - The count is read from the bytes. (ex: a list)
    #[inline]
    pub(crate) const fn new_counted(bytes: &'a [u8], count: usize) -> Self {
        Self {
            bytes,
            count,
            is_counted: true,
            base: PhantomData,
        }
    }
}

impl<'a, T: Element> ArrayElements<'a, T> {
    //! Size

    /// Gets the optional fixed size of the `count` of base elements.
    pub(crate) const fn fixed_size(count: usize) -> Option<usize> {
        match T::SIZE {
            Some(_) if T::IS_BIT => Some(count.div_ceil(8)),
            Some(size) => Some(size * count),
            None => None,
        }
    }
}

impl<'a, T: Element> ArrayElements<'a, T> {
    //! Validation

    /// Validates the array elements.
    ///
    /// # Errors
    /// Returns an error if the bytes are not a valid encoding of the elements.
    #[inline]
    pub(crate) fn validate(&self) -> Result<(), DecodeError> {
        self.validate_with(T::validate_element, T::validate_elements)
    }

    /// Validates the nested array elements, with the `levels` that are left for each element.
    ///
    /// # Errors
    /// - The bytes are not a valid encoding of the elements.
    /// - An element needs more than the `levels`.
    pub(crate) fn validate_nested(&self, levels: usize) -> Result<(), DecodeError> {
        if is_within_levels(levels, T::LEVELS) {
            return self.validate();
        }
        let validate = move |element: &[u8]| T::validate_nested_element(element, levels);
        self.validate_with(validate, |elements: &[u8]| match T::SIZE {
            Some(size) if size > 0 => elements.chunks_exact(size).try_for_each(validate),
            _ => Ok(()),
        })
    }

    /// Validates the elements with the `validate` & the `validate_all` functions.
    ///
    /// # Note
    /// - The `validate` function validates an element.
    /// - The `validate_all` function validates back-to-back elements.
    #[inline]
    fn validate_with<F, G>(&self, validate: F, validate_all: G) -> Result<(), DecodeError>
    where
        F: Fn(&[u8]) -> Result<(), DecodeError>,
        G: FnOnce(&[u8]) -> Result<(), DecodeError>,
    {
        match T::SIZE {
            Some(_) if T::IS_BIT => self.validate_bits(),
            Some(0) if !self.is_counted => self.validate_empty(validate),
            Some(size) if size > 0 => {
                check_exact_len(self.bytes, size.saturating_mul(self.count))?;
                validate_all(self.bytes)
            }
            None if T::IS_TEXT => self.validate_text(),
            Some(_) | None => self.validate_variable(validate),
        }
    }

    /// Validates the elements of text, as one run of text that each end splits.
    ///
    /// # Note
    /// - The run is UTF-8, so each element is UTF-8 when each end is the start of a character.
    /// - The start of a character isn't a continuation byte of the form `10xxxxxx`.
    /// - No elements are no bytes. Any other count starts with its end list.
    #[inline]
    fn validate_text(&self) -> Result<(), DecodeError> {
        if self.count == 0 {
            return check_exact_len(self.bytes, 0);
        }
        let ends: EncodedEndList<'_> = EncodedEndList::new(self.bytes, self.count)?;
        let len: usize = self.bytes.len();
        let start: usize = unsafe { ends.range_unchecked(0, len) }.start;
        check_utf8(unsafe { self.bytes.get_unchecked(start..) })?;
        for index in 0..self.count - 1 {
            let end: usize = unsafe { ends.end_unchecked(index, len) };
            if self
                .bytes
                .get(end)
                .is_some_and(|byte: &u8| *byte & 0b1100_0000 == 0b1000_0000)
            {
                return Err(DecodeError::InvalidUtf8);
            }
        }
        Ok(())
    }

    /// Validates the elements of no size, where the `validate` function validates an element.
    ///
    /// # Note
    /// - Every element is no bytes, so one of them is checked for all.
    fn validate_empty<F>(&self, validate: F) -> Result<(), DecodeError>
    where
        F: Fn(&[u8]) -> Result<(), DecodeError>,
    {
        check_exact_len(self.bytes, 0)?;
        if self.count > 0 {
            validate(self.bytes)?;
        }
        Ok(())
    }

    /// Validates the bit elements.
    ///
    /// # Note
    /// - The bits after the last element aren't used, so they must be 0.
    fn validate_bits(&self) -> Result<(), DecodeError> {
        check_exact_len(self.bytes, self.count.div_ceil(8))?;
        match self.bytes.last() {
            Some(last) if !self.count.is_multiple_of(8) => {
                check_unused_bits(*last, (self.count % 8) as u8)
            }
            _ => Ok(()),
        }
    }

    /// Validates the variable-size elements, where the `validate` function validates an element.
    ///
    /// # Note
    /// - No elements are no bytes. Any other count starts with its end list.
    #[inline]
    fn validate_variable<F>(&self, validate: F) -> Result<(), DecodeError>
    where
        F: Fn(&[u8]) -> Result<(), DecodeError>,
    {
        if self.count == 0 {
            return check_exact_len(self.bytes, 0);
        }
        let ends: EncodedEndList<'_> = EncodedEndList::new(self.bytes, self.count)?;
        for index in 0..self.count {
            validate(unsafe { ends.element_unchecked(self.bytes, index) })?;
        }
        Ok(())
    }
}

impl<'a, T: Element> ArrayElements<'a, T> {
    //! Elements

    /// Reads the element at the `index`.
    ///
    /// # Note
    /// - A bit element is read as the byte it is in a list. (see [Self::BIT_SET])
    ///
    /// # Safety
    /// The array elements must be valid, & the `index` must be less than the count.
    #[inline]
    pub(crate) unsafe fn read_unchecked(&self, index: usize) -> T::Ref<'a> {
        unsafe { T::read_element_unchecked(self.element_bytes_unchecked(index)) }
    }

    /// Gets the bytes of the element at the `index`.
    ///
    /// # Note
    /// - A bit element is the byte it is in a list. (see [Self::BIT_SET])
    ///
    /// # Safety
    /// The array elements must be valid, & the `index` must be less than the count.
    #[inline]
    pub(crate) unsafe fn element_bytes_unchecked(&self, index: usize) -> &'a [u8] {
        debug_assert!(index < self.count);

        match T::SIZE {
            Some(_) if T::IS_BIT => {
                if unsafe { decode_bool_bit_unchecked(self.bytes, index / 8, (index % 8) as u8) } {
                    Self::BIT_SET
                } else {
                    Self::BIT_CLEAR
                }
            }
            Some(size) if size > 0 || !self.is_counted => unsafe {
                self.bytes.get_unchecked(index * size..(index + 1) * size)
            },
            Some(_) | None => unsafe {
                EncodedEndList::new_unchecked(self.bytes, self.count)
                    .element_unchecked(self.bytes, index)
            },
        }
    }
}
