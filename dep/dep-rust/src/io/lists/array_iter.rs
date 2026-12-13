use crate::io::ArrayRef;
use crate::io::Element;
use core::iter::FusedIterator;

/// An iterator of the elements of an encoded array.
#[must_use]
#[derive(Clone, Debug)]
pub struct ArrayIter<'a, T, const N: usize> {
    array: ArrayRef<'a, T, N>,
    front: usize,
    back: usize,
}

impl<'a, T, const N: usize> ArrayIter<'a, T, N>
where
    T: Element,
{
    //! Construction

    /// Creates a new iterator of the elements of the `array`.
    pub const fn new(array: ArrayRef<'a, T, N>) -> Self {
        Self {
            array,
            front: 0,
            back: N,
        }
    }
}

impl<'a, T, const N: usize> Iterator for ArrayIter<'a, T, N>
where
    T: Element,
{
    type Item = T::Ref<'a>;

    #[inline]
    fn next(&mut self) -> Option<T::Ref<'a>> {
        if self.front < self.back {
            let element: T::Ref<'a> = unsafe { self.array.get_unchecked(self.front) };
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

impl<'a, T, const N: usize> DoubleEndedIterator for ArrayIter<'a, T, N>
where
    T: Element,
{
    #[inline]
    fn next_back(&mut self) -> Option<T::Ref<'a>> {
        if self.front < self.back {
            self.back -= 1;
            Some(unsafe { self.array.get_unchecked(self.back) })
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

impl<T, const N: usize> ExactSizeIterator for ArrayIter<'_, T, N> where T: Element {}

impl<T, const N: usize> FusedIterator for ArrayIter<'_, T, N> where T: Element {}
