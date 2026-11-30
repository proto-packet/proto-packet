use crate::DecodeError;
use crate::io::Element;
use crate::io::{ArrayElements, ArrayIter};
use std::fmt::{Debug, Formatter};
use std::hash::{Hash, Hasher};
use std::marker::PhantomData;

/// An encoded array of `N` elements.
///
/// # Note
/// - Fixed-size elements are back to back.
/// - `bool` elements are bits, 8 to a byte from its least significant bit.
/// - The bits after the last element are 0.
/// - Variable-size elements follow an end for each element except the last.
/// - An array has no count, since its length is part of its type.
/// - An array has one encoding, so two arrays are equal when their bytes are.
pub struct EncodedArray<'a, T, const N: usize> {
    bytes: &'a [u8],
    base: PhantomData<T>,
}

impl<T, const N: usize> EncodedArray<'_, T, N>
where
    T: Element,
{
    //! Layout

    /// The size of the encoded array, or `None` for an array of variable-size elements.
    pub(crate) const SIZE: Option<usize> = ArrayElements::<T>::fixed_size(N);
}

impl<T, const N: usize> EncodedArray<'_, T, N>
where
    T: Element,
{
    //! Validation

    /// Validates the `bytes` of an array.
    ///
    /// # Errors
    /// Returns an error if the `bytes` are not a valid encoding.
    pub fn validate(bytes: &[u8]) -> Result<(), DecodeError> {
        ArrayElements::<T>::new(bytes, N).validate()
    }

    /// Validates the `bytes` of an array, with the `levels` that are left for each element.
    ///
    /// # Note
    /// - An array isn't a level, so its elements have the `levels` of what holds it.
    ///
    /// # Errors
    /// - The `bytes` are not a valid encoding.
    /// - An element needs more than the `levels`.
    pub fn validate_nested(bytes: &[u8], levels: usize) -> Result<(), DecodeError> {
        ArrayElements::<T>::new(bytes, N).validate_nested(levels)
    }
}

impl<'a, T, const N: usize> EncodedArray<'a, T, N>
where
    T: Element,
{
    //! Construction

    /// Creates a new ref with the `bytes`.
    ///
    /// # Errors
    /// Returns an error if the `bytes` are not a valid encoding.
    pub fn new(bytes: &'a [u8]) -> Result<Self, DecodeError> {
        Self::validate(bytes)?;
        Ok(Self {
            bytes,
            base: PhantomData,
        })
    }

    /// Creates a new ref with the `bytes`, without validating them.
    ///
    /// # Safety
    /// The `bytes` must be a valid encoding.
    #[must_use]
    pub const unsafe fn new_unchecked(bytes: &'a [u8]) -> Self {
        Self {
            bytes,
            base: PhantomData,
        }
    }
}

impl<T, const N: usize> Copy for EncodedArray<'_, T, N> {}

impl<T, const N: usize> Clone for EncodedArray<'_, T, N> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<T, const N: usize> Eq for EncodedArray<'_, T, N> {}

impl<T, const N: usize> PartialEq for EncodedArray<'_, T, N> {
    fn eq(&self, other: &Self) -> bool {
        self.bytes == other.bytes
    }
}

impl<T, const N: usize> Hash for EncodedArray<'_, T, N> {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.bytes.hash(state);
    }
}

impl<'a, T, const N: usize> EncodedArray<'a, T, N>
where
    T: Element,
{
    //! Properties

    /// Gets the encoded bytes.
    #[must_use]
    pub const fn as_bytes(&self) -> &'a [u8] {
        self.bytes
    }

    /// Gets the number of elements.
    #[must_use]
    pub const fn len(&self) -> usize {
        N
    }

    /// Checks if the array has no elements.
    #[must_use]
    pub const fn is_empty(&self) -> bool {
        N == 0
    }

    /// Gets the element at the `index`.
    #[must_use]
    pub fn get(&self, index: usize) -> Option<T::Ref<'a>> {
        if index < N {
            Some(unsafe { self.get_unchecked(index) })
        } else {
            None
        }
    }

    /// Gets the element at the `index`, without checking the `index`.
    ///
    /// # Safety
    /// The `index` must be less than the number of elements.
    #[must_use]
    pub unsafe fn get_unchecked(&self, index: usize) -> T::Ref<'a> {
        unsafe { ArrayElements::<T>::new(self.bytes, N).read_unchecked(index) }
    }
}

impl<'a, T, const N: usize> EncodedArray<'a, T, N>
where
    T: Element,
{
    //! Elements

    /// Gets the iterator of the elements.
    pub fn iter(&self) -> ArrayIter<'a, T, N> {
        ArrayIter::new(*self)
    }

    /// Decodes the array.
    #[must_use]
    pub fn decode(&self) -> [T; N] {
        std::array::from_fn(|index: usize| T::decode_element(unsafe { self.get_unchecked(index) }))
    }

    /// Decodes the array into a `Box`.
    ///
    /// # Note
    /// - The array isn't on the stack, so a large one can't overflow the stack.
    #[must_use]
    pub fn decode_boxed(&self) -> Box<[T; N]> {
        let elements: Box<[T]> = self.iter().map(T::decode_element).collect();
        debug_assert_eq!(elements.len(), N);

        // the slice has the `N` elements of the array, so it has the layout of the array
        unsafe { Box::from_raw(Box::into_raw(elements).cast::<[T; N]>()) }
    }
}

impl<'a, T, const N: usize> IntoIterator for EncodedArray<'a, T, N>
where
    T: Element,
{
    type Item = T::Ref<'a>;
    type IntoIter = ArrayIter<'a, T, N>;

    fn into_iter(self) -> ArrayIter<'a, T, N> {
        self.iter()
    }
}

impl<T, const N: usize> Debug for EncodedArray<'_, T, N> {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("EncodedArray")
            .field("bytes", &self.bytes)
            .finish()
    }
}
