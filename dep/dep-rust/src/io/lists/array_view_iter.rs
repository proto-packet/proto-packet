use crate::io::ArrayIter;
use crate::io::Element;

/// An iterator of the elements of any form of an array.
#[must_use]
#[derive(Clone, Debug)]
pub enum ArrayViewIter<'a, T, const N: usize> {
    /// The elements of a native array.
    Native(std::slice::Iter<'a, T>),

    /// The elements of an encoded array.
    Encoded(ArrayIter<'a, T, N>),
}

impl<'a, T, const N: usize> Iterator for ArrayViewIter<'a, T, N>
where
    T: Element,
{
    type Item = T::View<'a>;

    fn next(&mut self) -> Option<T::View<'a>> {
        match self {
            Self::Native(native) => native.next().map(T::element_view),
            Self::Encoded(encoded) => encoded.next().map(T::ref_view),
        }
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        match self {
            Self::Native(native) => native.size_hint(),
            Self::Encoded(encoded) => encoded.size_hint(),
        }
    }
}

impl<T, const N: usize> ExactSizeIterator for ArrayViewIter<'_, T, N> where T: Element {}
