use crate::io::{ArrayElements, Element, MapRef};
use core::iter::FusedIterator;

/// An iterator of the values of an encoded map, in the order of their keys.
#[must_use]
#[derive(Clone, Debug)]
pub struct MapValuesIter<'a, V> {
    values: ArrayElements<'a, V>,
    front: usize,
    back: usize,
}

impl<'a, V> MapValuesIter<'a, V>
where
    V: Element,
{
    //! Construction

    /// Creates a new iterator of the values of the `map`.
    pub fn new<K>(map: MapRef<'a, K, V>) -> Self
    where
        K: Element,
    {
        let back: usize = map.len();
        Self {
            values: map.value_elements(),
            front: 0,
            back,
        }
    }
}

impl<'a, V> Iterator for MapValuesIter<'a, V>
where
    V: Element,
{
    type Item = V::Ref<'a>;

    #[inline]
    fn next(&mut self) -> Option<V::Ref<'a>> {
        if self.front < self.back {
            let value: V::Ref<'a> = unsafe { self.values.read_unchecked(self.front) };
            self.front += 1;
            Some(value)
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
    fn nth(&mut self, n: usize) -> Option<V::Ref<'a>> {
        let left: usize = self.back - self.front;
        if n >= left {
            self.front = self.back;
            return None;
        }
        self.front += n;
        self.next()
    }
}

impl<'a, V> DoubleEndedIterator for MapValuesIter<'a, V>
where
    V: Element,
{
    #[inline]
    fn next_back(&mut self) -> Option<V::Ref<'a>> {
        if self.front < self.back {
            self.back -= 1;
            Some(unsafe { self.values.read_unchecked(self.back) })
        } else {
            None
        }
    }

    #[inline]
    fn nth_back(&mut self, n: usize) -> Option<V::Ref<'a>> {
        let left: usize = self.back - self.front;
        if n >= left {
            self.back = self.front;
            return None;
        }
        self.back -= n;
        self.next_back()
    }
}

impl<V> ExactSizeIterator for MapValuesIter<'_, V> where V: Element {}

impl<V> FusedIterator for MapValuesIter<'_, V> where V: Element {}
