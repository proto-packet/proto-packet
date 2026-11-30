use crate::io::{ArrayElements, EncodedMap};
use crate::io::{Element, ListIter};

/// An iterator of the entries of an encoded map, in the order of their keys.
#[must_use]
#[derive(Clone, Debug)]
pub struct MapIter<'a, K, V> {
    keys: ListIter<'a, K>,
    values: ArrayElements<'a, V>,
    index: usize,
}

impl<'a, K, V> MapIter<'a, K, V>
where
    K: Element,
    V: Element,
{
    //! Construction

    /// Creates a new iterator of the entries of the `map`.
    pub fn new(map: EncodedMap<'a, K, V>) -> Self {
        Self {
            keys: map.keys().iter(),
            values: map.values(),
            index: 0,
        }
    }
}

impl<'a, K, V> Iterator for MapIter<'a, K, V>
where
    K: Element,
    V: Element,
{
    type Item = (K::Ref<'a>, V::Ref<'a>);

    fn next(&mut self) -> Option<(K::Ref<'a>, V::Ref<'a>)> {
        let key: K::Ref<'a> = self.keys.next()?;
        let value: V::Ref<'a> = unsafe { self.values.read_unchecked(self.index) };
        self.index += 1;
        Some((key, value))
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        self.keys.size_hint()
    }
}

impl<K, V> ExactSizeIterator for MapIter<'_, K, V>
where
    K: Element,
    V: Element,
{
}
