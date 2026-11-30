use crate::DecodeError;
use crate::io::{check_nested_levels, cmp_written_bytes};
use std::cmp::Ordering;

/// A type that can be an element of a list.
///
/// # Note
/// - Each function has `element` or `ref` in its name, so it shares no name with another trait.
pub trait Element: Sized + Ord + 'static {
    /// The element read from its encoded bytes. (ex: `&str` for a `String`)
    type Ref<'a>: Copy;

    /// The element read from any form of a list. (ex: the view of a struct)
    type View<'a>: Copy;

    /// The size of every encoded element, or `None` for a variable-size type.
    const SIZE: Option<usize>;

    /// The most levels an element has, counting itself, or `None` for elements with no most.
    ///
    /// # Note
    /// - A struct that holds itself has no most levels.
    /// - A struct, a message or a variant is a level. (see [crate::io::MAX_NESTED_LEVELS])
    /// - A value in a struct, a message or a variant is a level below it.
    const LEVELS: Option<usize>;

    /// If an element of an array is one bit of it, which only a `bool` is.
    ///
    /// # Note
    /// - A `bool` is still a byte in a list, where it is 0 or 1.
    const IS_BIT: bool = false;

    /// If an element is UTF-8 text, which only a `string` is.
    ///
    /// # Note
    /// - The elements of a list or an array of text are checked as one run of text.
    const IS_TEXT: bool = false;

    /// If the order of the type is the order of its encoded bytes.
    ///
    /// # Note
    /// - Only a message & a variant are ordered by their encoded bytes.
    /// - A map finds such a key by encoding it once & comparing its bytes.
    const IS_ORDERED_BY_BYTES: bool = false;

    /// If no element is all zero bytes, which only an enum & a variant are.
    ///
    /// # Note
    /// - An enum & a variant are never zeros, since 0 is never a tag number.
    /// - An empty element is all zero bytes too.
    /// - An optional element of such a type has no presence byte.
    /// - An absent element of such a type is zeros, or no bytes when the type is variable-size.
    const IS_NEVER_ZERO: bool = false;

    /// Validates the `bytes` of an element, with every level left for it.
    ///
    /// # Errors
    /// Returns an error if the `bytes` are not a valid element.
    fn validate_element(bytes: &[u8]) -> Result<(), DecodeError>;

    /// Validates the `bytes` of an element, with the `levels` that are left for it.
    ///
    /// # Note
    /// - A struct, a message or a variant needs one of the `levels`, & a value in it has one less.
    /// - The default checks the most levels of the type, & then validates the element.
    /// - The default is all a type needs when every element fits wherever its type does.
    /// - A type that counts the levels of an element replaces the default.
    /// - A type whose elements have no most levels replaces it too, since the default rejects them.
    ///
    /// # Errors
    /// - The `bytes` are not a valid element.
    /// - The element needs more than the `levels`.
    #[inline]
    fn validate_nested_element(bytes: &[u8], levels: usize) -> Result<(), DecodeError> {
        match Self::LEVELS {
            Some(most) => {
                check_nested_levels(levels, most)?;
                Self::validate_element(bytes)
            }
            None => Err(DecodeError::NestedTooDeep),
        }
    }

    /// Validates the `bytes` of elements stored back to back, with every level left for each.
    ///
    /// # Note
    /// - The elements of a fixed size are stored back to back.
    /// - A type overrides this when it can check its elements faster together than one at a time.
    /// - A number that is always valid overrides it, since it has nothing to check.
    /// - The `bytes` are a whole number of elements, which the list or the array checks.
    ///
    /// # Errors
    /// Returns an error if an element is not valid.
    fn validate_elements(bytes: &[u8]) -> Result<(), DecodeError> {
        if let Some(size) = Self::SIZE
            && size > 0
        {
            for element in bytes.chunks_exact(size) {
                Self::validate_element(element)?;
            }
        }
        Ok(())
    }

    /// Reads the element from its `bytes`.
    ///
    /// # Safety
    /// The `bytes` must be a valid element.
    unsafe fn read_element_unchecked(bytes: &[u8]) -> Self::Ref<'_>;

    /// Decodes the read `element`.
    fn decode_element(element: Self::Ref<'_>) -> Self;

    /// Decodes the read `element` into a `Box`.
    ///
    /// # Note
    /// - An array decodes straight into the `Box`, so a large one can't overflow the stack.
    fn decode_element_boxed(element: Self::Ref<'_>) -> Box<Self> {
        Box::new(Self::decode_element(element))
    }

    /// Decodes the elements that are stored back to back in the `bytes`.
    ///
    /// # Note
    /// - The elements of a fixed size are stored back to back.
    /// - A type overrides this when it can decode its elements faster together than one at a time.
    /// - A number whose bytes are its value overrides it, so its elements are copied.
    ///
    /// # Safety
    /// The `bytes` must be valid elements, & a whole number of them.
    #[must_use]
    unsafe fn decode_elements_unchecked(bytes: &[u8]) -> Vec<Self> {
        match Self::SIZE {
            Some(size) if size > 0 => bytes
                .chunks_exact(size)
                .map(|element: &[u8]| {
                    Self::decode_element(unsafe { Self::read_element_unchecked(element) })
                })
                .collect(),
            _ => Vec::default(),
        }
    }

    /// Gets the view of the element.
    fn element_view(&self) -> Self::View<'_>;

    /// Gets the view of the read `element`.
    fn ref_view(element: Self::Ref<'_>) -> Self::View<'_>;

    /// Checks if the element equals the read `element`.
    fn eq_element(&self, element: Self::Ref<'_>) -> bool;

    /// Compares the element to the read `element`, in the order of the type.
    ///
    /// # Note
    /// - A type overrides this when it can compare without decoding the read element.
    fn cmp_element(&self, element: Self::Ref<'_>) -> Ordering {
        self.cmp(&Self::decode_element(element))
    }

    /// Compares two read elements, in the order of the type.
    ///
    /// # Note
    /// - A type overrides this when it can compare the elements without decoding them.
    fn cmp_refs(a: Self::Ref<'_>, b: Self::Ref<'_>) -> Ordering {
        Self::decode_element(a).cmp(&Self::decode_element(b))
    }

    /// Compares the element to the `other` element by their encoded bytes.
    ///
    /// # Note
    /// - The order of the encoded bytes is the order of a message & of a variant.
    /// - An element of a fixed size is written to the stack to compare. (see [cmp_written_bytes])
    /// - Any other element is written to the heap to compare.
    /// - A type overrides this when it can compare its bytes without writing them.
    fn cmp_bytes(&self, other: &Self) -> Ordering {
        cmp_written_bytes(self, other)
    }

    /// Gets the length of the encoded element, with every level left for it.
    ///
    /// # Errors
    /// Returns an error if the element can't be encoded.
    fn element_len(&self) -> Result<usize, DecodeError>;

    /// Gets the length of the encoded element, with the `levels` that are left for it.
    ///
    /// # Note
    /// - An element gets its length before it is written, so a writer checks its levels here.
    /// - The default checks the most levels of the type, & then gets the length.
    /// - The default checks the levels like [Element::validate_nested_element] does.
    /// - A type that replaces [Element::validate_nested_element] replaces this function too.
    ///
    /// # Errors
    /// Returns an error if the element can't be encoded, or if it needs more than the `levels`.
    #[inline]
    fn element_len_nested(&self, levels: usize) -> Result<usize, DecodeError> {
        match Self::LEVELS {
            Some(most) => {
                check_nested_levels(levels, most)?;
                self.element_len()
            }
            None => Err(DecodeError::NestedTooDeep),
        }
    }

    /// Writes the encoded element to the start of the `target`. Returns its length.
    ///
    /// # Errors
    /// Returns an error if the element can't be encoded.
    ///
    /// # Safety
    /// The encoded element must be within the `target`.
    unsafe fn encode_element_unchecked(&self, target: &mut [u8]) -> usize;

    /// Writes the encoded `elements` to the start of the `target`. Returns their length.
    ///
    /// # Note
    /// - The elements are written back to back, which the elements of a fixed size are.
    /// - A type overrides this when it can write its elements faster together than one at a time.
    /// - A number whose bytes are its value overrides it, so its elements are copied.
    ///
    /// # Errors
    /// Returns an error if an element can't be encoded.
    ///
    /// # Safety
    /// The encoded elements must be within the `target`.
    unsafe fn encode_elements_unchecked(elements: &[Self], target: &mut [u8]) -> usize {
        let mut end: usize = 0;
        for element in elements {
            let target: &mut [u8] = unsafe { target.get_unchecked_mut(end..) };
            end += unsafe { element.encode_element_unchecked(target) };
        }
        end
    }
}
