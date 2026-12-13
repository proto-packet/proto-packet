use crate::io::{ArrayElements, Element, ListRef, MapRef};
use core::iter::FusedIterator;

/// An iterator of the entries of an encoded map, in the order of their keys.
#[must_use]
#[derive(Clone, Debug)]
pub struct MapIter<'a, K, V> {
    keys: ListRef<'a, K>,
    values: ArrayElements<'a, V>,
    front: usize,
    back: usize,
}

impl<'a, K, V> MapIter<'a, K, V>
where
    K: Element,
    V: Element,
{
    //! Construction

    /// Creates a new iterator of the entries of the `map`.
    pub fn new(map: MapRef<'a, K, V>) -> Self {
        let keys: ListRef<'a, K> = map.keys();
        let back: usize = keys.len();
        Self {
            keys,
            values: map.value_elements(),
            front: 0,
            back,
        }
    }
}

impl<'a, K, V> Iterator for MapIter<'a, K, V>
where
    K: Element,
    V: Element,
{
    type Item = (K::Ref<'a>, V::Ref<'a>);

    #[inline]
    fn next(&mut self) -> Option<(K::Ref<'a>, V::Ref<'a>)> {
        if self.front < self.back {
            let index: usize = self.front;
            self.front += 1;
            let key: K::Ref<'a> = unsafe { self.keys.get_unchecked(index) };
            let value: V::Ref<'a> = unsafe { self.values.read_unchecked(index) };
            Some((key, value))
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
    fn nth(&mut self, n: usize) -> Option<(K::Ref<'a>, V::Ref<'a>)> {
        let left: usize = self.back - self.front;
        if n >= left {
            self.front = self.back;
            return None;
        }
        self.front += n;
        self.next()
    }
}

impl<'a, K, V> DoubleEndedIterator for MapIter<'a, K, V>
where
    K: Element,
    V: Element,
{
    #[inline]
    fn next_back(&mut self) -> Option<(K::Ref<'a>, V::Ref<'a>)> {
        if self.front < self.back {
            self.back -= 1;
            let key: K::Ref<'a> = unsafe { self.keys.get_unchecked(self.back) };
            let value: V::Ref<'a> = unsafe { self.values.read_unchecked(self.back) };
            Some((key, value))
        } else {
            None
        }
    }

    #[inline]
    fn nth_back(&mut self, n: usize) -> Option<(K::Ref<'a>, V::Ref<'a>)> {
        let left: usize = self.back - self.front;
        if n >= left {
            self.back = self.front;
            return None;
        }
        self.back -= n;
        self.next_back()
    }
}

impl<K, V> ExactSizeIterator for MapIter<'_, K, V>
where
    K: Element,
    V: Element,
{
}

impl<K, V> FusedIterator for MapIter<'_, K, V>
where
    K: Element,
    V: Element,
{
}
