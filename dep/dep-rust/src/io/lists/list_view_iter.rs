use crate::io::{Element, ListIter};
use core::iter::FusedIterator;

/// An iterator of the elements of any form of a list.
#[must_use]
#[derive(Clone, Debug)]
pub enum ListViewIter<'a, T> {
    /// The elements of a native list.
    Native(core::slice::Iter<'a, T>),

    /// The elements of an encoded list.
    Encoded(ListIter<'a, T>),
}

impl<'a, T> Iterator for ListViewIter<'a, T>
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

    #[inline]
    fn nth(&mut self, n: usize) -> Option<T::View<'a>> {
        match self {
            Self::Native(native) => native.nth(n).map(T::element_view),
            Self::Encoded(encoded) => encoded.nth(n).map(T::ref_view),
        }
    }
}

impl<'a, T> DoubleEndedIterator for ListViewIter<'a, T>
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

    #[inline]
    fn nth_back(&mut self, n: usize) -> Option<T::View<'a>> {
        match self {
            Self::Native(native) => native.nth_back(n).map(T::element_view),
            Self::Encoded(encoded) => encoded.nth_back(n).map(T::ref_view),
        }
    }
}

impl<T> ExactSizeIterator for ListViewIter<'_, T> where T: Element {}

impl<T> FusedIterator for ListViewIter<'_, T> where T: Element {}
