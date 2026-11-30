use crate::io::{Element, ListIter};

/// An iterator of the elements of any form of a list.
#[must_use]
#[derive(Clone, Debug)]
pub enum ListViewIter<'a, T> {
    /// The elements of a native list.
    Native(std::slice::Iter<'a, T>),

    /// The elements of an encoded list.
    Encoded(ListIter<'a, T>),
}

impl<'a, T> Iterator for ListViewIter<'a, T>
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

impl<T> ExactSizeIterator for ListViewIter<'_, T> where T: Element {}
