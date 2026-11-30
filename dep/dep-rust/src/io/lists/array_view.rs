use crate::io::Element;
use crate::io::{ArrayViewIter, EncodedArray};
use std::fmt::{Debug, Formatter};

/// The elements of any form of an array of `N` elements.
pub enum ArrayView<'a, T, const N: usize> {
    /// A native array.
    Native(&'a [T; N]),

    /// An encoded array.
    Encoded(EncodedArray<'a, T, N>),
}

impl<'a, T, const N: usize> From<&'a [T; N]> for ArrayView<'a, T, N> {
    fn from(value: &'a [T; N]) -> Self {
        Self::Native(value)
    }
}

impl<'a, T, const N: usize> From<EncodedArray<'a, T, N>> for ArrayView<'a, T, N> {
    fn from(value: EncodedArray<'a, T, N>) -> Self {
        Self::Encoded(value)
    }
}

impl<T, const N: usize> Copy for ArrayView<'_, T, N> {}

impl<T, const N: usize> Clone for ArrayView<'_, T, N> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<T, const N: usize> Eq for ArrayView<'_, T, N> where T: Element {}

impl<T, const N: usize> PartialEq for ArrayView<'_, T, N>
where
    T: Element,
{
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Native(a), Self::Native(b)) => a == b,
            (Self::Native(a), Self::Encoded(b)) | (Self::Encoded(b), Self::Native(a)) => a
                .iter()
                .zip(b.iter())
                .all(|(a, b): (&T, T::Ref<'_>)| a.eq_element(b)),
            (Self::Encoded(a), Self::Encoded(b)) => a == b,
        }
    }
}

impl<'a, T, const N: usize> ArrayView<'a, T, N>
where
    T: Element,
{
    //! Properties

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
    pub fn get(&self, index: usize) -> Option<T::View<'a>> {
        match self {
            Self::Native(native) => native.get(index).map(T::element_view),
            Self::Encoded(encoded) => encoded.get(index).map(T::ref_view),
        }
    }

    /// Gets the iterator of the elements.
    pub fn iter(&self) -> ArrayViewIter<'a, T, N> {
        match self {
            Self::Native(native) => ArrayViewIter::Native(native.iter()),
            Self::Encoded(encoded) => ArrayViewIter::Encoded(encoded.iter()),
        }
    }
}

impl<'a, T, const N: usize> IntoIterator for ArrayView<'a, T, N>
where
    T: Element,
{
    type Item = T::View<'a>;
    type IntoIter = ArrayViewIter<'a, T, N>;

    fn into_iter(self) -> ArrayViewIter<'a, T, N> {
        self.iter()
    }
}

impl<T, const N: usize> Debug for ArrayView<'_, T, N>
where
    T: Debug,
{
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Native(native) => f.debug_tuple("Native").field(native).finish(),
            Self::Encoded(encoded) => f.debug_tuple("Encoded").field(encoded).finish(),
        }
    }
}
