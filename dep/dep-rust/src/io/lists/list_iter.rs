use crate::io::{Element, ListRef};
use core::iter::FusedIterator;

/// An iterator of the elements of an encoded list.
#[must_use]
#[derive(Clone, Debug)]
pub struct ListIter<'a, T> {
    list: ListRef<'a, T>,
    front: usize,
    back: usize,
}

impl<'a, T> ListIter<'a, T>
where
    T: Element,
{
    //! Construction

    /// Creates a new iterator of the elements of the `list`.
    pub fn new(list: ListRef<'a, T>) -> Self {
        Self {
            list,
            front: 0,
            back: list.len(),
        }
    }
}

impl<'a, T> Iterator for ListIter<'a, T>
where
    T: Element,
{
    type Item = T::Ref<'a>;

    #[inline]
    fn next(&mut self) -> Option<T::Ref<'a>> {
        if self.front < self.back {
            let element: T::Ref<'a> = unsafe { self.list.get_unchecked(self.front) };
            self.front += 1;
            Some(element)
        } else {
            None
        }
    }

    #[inline]
    fn size_hint(&self) -> (usize, Option<usize>) {
        let left: usize = self.back - self.front;
        (left, Some(left))
    }

    #[inline]
    fn nth(&mut self, n: usize) -> Option<T::Ref<'a>> {
        let left: usize = self.back - self.front;
        if n >= left {
            self.front = self.back;
            return None;
        }
        self.front += n;
        self.next()
    }
}

impl<'a, T> DoubleEndedIterator for ListIter<'a, T>
where
    T: Element,
{
    #[inline]
    fn next_back(&mut self) -> Option<T::Ref<'a>> {
        if self.front < self.back {
            self.back -= 1;
            Some(unsafe { self.list.get_unchecked(self.back) })
        } else {
            None
        }
    }

    #[inline]
    fn nth_back(&mut self, n: usize) -> Option<T::Ref<'a>> {
        let left: usize = self.back - self.front;
        if n >= left {
            self.back = self.front;
            return None;
        }
        self.back -= n;
        self.next_back()
    }
}

impl<T> ExactSizeIterator for ListIter<'_, T> where T: Element {}

impl<T> FusedIterator for ListIter<'_, T> where T: Element {}
