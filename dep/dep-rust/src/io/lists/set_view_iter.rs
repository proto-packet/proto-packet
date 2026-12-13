use crate::io::{Element, ListIter};
use core::iter::FusedIterator;

/// An iterator of the elements of any form of a set, in their order.
#[must_use]
#[derive(Clone, Debug)]
pub enum SetViewIter<'a, T> {
    /// The elements of a native set.
    Native(alloc::collections::btree_set::Iter<'a, T>),

    /// The elements of an encoded set.
    Encoded(ListIter<'a, T>),
}

impl<'a, T> Iterator for SetViewIter<'a, T>
where
    T: Element,
{
    type Item = T::View<'a>;

    #[inline]
    fn next(&mut self) -> Option<T::View<'a>> {
        match self {
            Self::Native(native) => native.next().map(T::element_view),
            Self::Encoded(encoded) => encoded.next().map(T::ref_view),
        }
    }

    #[inline]
    fn size_hint(&self) -> (usize, Option<usize>) {
        match self {
            Self::Native(native) => native.size_hint(),
            Self::Encoded(encoded) => encoded.size_hint(),
        }
    }
}

impl<'a, T> DoubleEndedIterator for SetViewIter<'a, T>
where
    T: Element,
{
    #[inline]
    fn next_back(&mut self) -> Option<T::View<'a>> {
        match self {
            Self::Native(native) => native.next_back().map(T::element_view),
            Self::Encoded(encoded) => encoded.next_back().map(T::ref_view),
        }
    }
}

impl<T> ExactSizeIterator for SetViewIter<'_, T> where T: Element {}

impl<T> FusedIterator for SetViewIter<'_, T> where T: Element {}
