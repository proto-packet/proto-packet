use crate::io::Element;
use crate::io::MapIter;

/// An iterator of the entries of any form of a map, in the order of their keys.
#[must_use]
#[derive(Clone, Debug)]
pub enum MapViewIter<'a, K, V> {
    /// The entries of a native map.
    Native(std::collections::btree_map::Iter<'a, K, V>),

    /// The entries of an encoded map.
    Encoded(MapIter<'a, K, V>),
}

impl<'a, K, V> Iterator for MapViewIter<'a, K, V>
where
    K: Element,
    V: Element,
{
    type Item = (K::View<'a>, V::View<'a>);

    fn next(&mut self) -> Option<(K::View<'a>, V::View<'a>)> {
        match self {
            Self::Native(native) => native
                .next()
                .map(|(key, value): (&'a K, &'a V)| (key.element_view(), value.element_view())),
            Self::Encoded(encoded) => {
                encoded
                    .next()
                    .map(|(key, value): (K::Ref<'a>, V::Ref<'a>)| {
                        (K::ref_view(key), V::ref_view(value))
                    })
            }
        }
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        match self {
            Self::Native(native) => native.size_hint(),
            Self::Encoded(encoded) => encoded.size_hint(),
        }
    }
}

impl<K, V> ExactSizeIterator for MapViewIter<'_, K, V>
where
    K: Element,
    V: Element,
{
}
