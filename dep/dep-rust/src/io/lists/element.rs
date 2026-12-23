use crate::Error;
use crate::io::{Source, validate_each_ended};
use crate::support::{check_nested_levels, cmp_written_bytes};
use alloc::boxed::Box;
use alloc::vec::Vec;
use core::cmp::Ordering;

/// A native type that can be read from its encoding, and so can be an element of a list.
///
/// # Note
/// - The type is written as the source of itself. (see [Source])
/// - The functions are named for elements and refs, so they share no name with another trait.
///
/// # Safety
/// - Every encoded element of a type with a [Element::SIZE] has that size.
/// - [Element::validate_element] only accepts bytes that [Element::read_element_unchecked] can read.
/// - So do [Element::validate_nested_element], [Element::validate_elements] and
///   [Element::validate_ended_elements], for each element.
/// - The flags of the type are only set when its encoding is stored that way.
pub unsafe trait Element: Source<Native = Self> + Ord + Sized + 'static {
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

    /// If an element of an array or a list is one bit of it, which only a `bool` is.
    ///
    /// # Note
    /// - A list of them is stored like a bitset.
    /// - A `bool` on its own is still a byte, where it is 0 or 1.
    const IS_BIT: bool = false;

    /// If the order of the type is the order of its encoded bytes.
    ///
    /// # Note
    /// - Only a message and a variant are ordered by their encoded bytes.
    /// - A map finds such a key by encoding it once and comparing its bytes.
    const IS_ORDERED_BY_BYTES: bool = false;

    /// If no element is all zero bytes, which only an enum and a variant are.
    ///
    /// # Note
    /// - An enum and a variant are never zeros, since 0 is never a tag number.
    /// - An empty element is all zero bytes too.
    /// - An optional element of such a type has no presence byte.
    /// - An absent element of such a type is zeros, or no bytes when the type is variable-size.
    const IS_NEVER_ZERO: bool = false;

    /// If the type is a plain struct whose memory layout matches its encoded bytes.
    ///
    /// # Note
    /// - A plain struct is `#[repr(C)]`, fixed-size, non-empty, and has no padding.
    /// - On little-endian targets its bytes in memory are its encoding, so a list of them is
    ///   copied directly once validated.
    const IS_PLAIN: bool = false;

    /// Validates the `bytes` of an element, with every level left for it.
    ///
    /// # Errors
    /// Returns an error if the `bytes` are not a valid element.
    fn validate_element(bytes: &[u8]) -> Result<(), Error>;

    /// Validates the `bytes` of an element, with the `levels` that are left for it.
    ///
    /// # Note
    /// - A struct, a message or a variant needs one of the `levels`, and a value in it has one
    ///   less.
    /// - The default checks the most levels of the type, and then validates the element.
    /// - The default is all a type needs when every element fits wherever its type does.
    /// - A type that counts the levels of an element replaces the default.
    /// - A type whose elements have no most levels replaces it too, since the default rejects them.
    ///
    /// # Errors
    /// - The `bytes` are not a valid element.
    /// - The element needs more than the `levels`.
    #[inline]
    fn validate_nested_element(bytes: &[u8], levels: usize) -> Result<(), Error> {
        match Self::LEVELS {
            Some(most) => {
                check_nested_levels(levels, most)?;
                Self::validate_element(bytes)
            }
            None => Err(Error::NestedTooDeep),
        }
    }

    /// Validates the `bytes` of elements stored back to back, with every level left for each.
    ///
    /// # Note
    /// - The elements of a fixed size are stored back to back.
    /// - A type overrides this when it can check its elements faster together than one at a time.
    /// - A number that is always valid overrides it, since it has nothing to check.
    /// - The `bytes` are a whole number of elements, which the list or the array checks.
    /// - Only elements of a fixed size other than 0 are stored back to back.
    ///
    /// # Errors
    /// Returns an error if an element is not valid.
    fn validate_elements(bytes: &[u8]) -> Result<(), Error> {
        debug_assert!(matches!(Self::SIZE, Some(size) if size > 0));

        if let Some(size) = Self::SIZE
            && size > 0
        {
            let chunks = bytes.chunks_exact(size);
            if !chunks.remainder().is_empty() {
                return Err(Error::InvalidList);
            }
            for element in chunks {
                Self::validate_element(element)?;
            }
        }
        Ok(())
    }

    /// Validates the `bytes` of the `count` elements that follow their end list, with every level.
    ///
    /// # Note
    /// - Variable-size elements follow an end list, with the end of each element but the last.
    /// - The default validates the end list, and then each element.
    /// - A type overrides this when it can check its elements faster together than one at a time.
    /// - A string overrides it, since its elements are checked as one run of text.
    ///
    /// # Errors
    /// Returns an error if the end list or an element is not valid.
    fn validate_ended_elements(bytes: &[u8], count: usize) -> Result<(), Error> {
        validate_each_ended(bytes, count, Self::validate_element)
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
    /// The `bytes` must be valid elements, and a whole number of them.
    #[must_use]
    unsafe fn decode_elements_unchecked(bytes: &[u8]) -> Vec<Self> {
        debug_assert!(matches!(Self::SIZE, Some(size) if size > 0));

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
    /// - The order of the encoded bytes is the order of a message and of a variant.
    /// - An element of a fixed size of at most 64 bytes is written to the stack to compare.
    /// - Any other element is written to the heap to compare.
    /// - A type overrides this when it can compare its bytes without writing them.
    fn cmp_element_bytes(&self, other: &Self) -> Ordering {
        cmp_written_bytes(self, other)
    }
}
