use crate::io::{Element, ListIter};

/// An iterator of the elements of any form of a set, in their order.
#[must_use]
#[derive(Clone, Debug)]
pub enum SetViewIter<'a, T> {
    /// The elements of a native set.
    Native(std::collections::btree_set::Iter<'a, T>),

    /// The elements of an encoded set.
    Encoded(ListIter<'a, T>),
}

impl<'a, T> Iterator for SetViewIter<'a, T>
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

impl<T> ExactSizeIterator for SetViewIter<'_, T> where T: Element {}
