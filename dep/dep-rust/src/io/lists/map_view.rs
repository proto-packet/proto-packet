use crate::io::Element;
use crate::io::{Lookup, MapRef, MapViewIter};
use alloc::collections::BTreeMap;
use core::borrow::Borrow;
use core::fmt::{Debug, Formatter};

/// The entries of any form of a map.
#[must_use]
pub enum MapView<'a, K, V> {
    /// A native map.
    Native(&'a BTreeMap<K, V>),

    /// An encoded map.
    Encoded(MapRef<'a, K, V>),
}

impl<'a, K, V> From<&'a BTreeMap<K, V>> for MapView<'a, K, V> {
    fn from(value: &'a BTreeMap<K, V>) -> Self {
        Self::Native(value)
    }
}

impl<'a, K, V> From<MapRef<'a, K, V>> for MapView<'a, K, V> {
    fn from(value: MapRef<'a, K, V>) -> Self {
        Self::Encoded(value)
    }
}

impl<K, V> Copy for MapView<'_, K, V> {}

impl<K, V> Clone for MapView<'_, K, V> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<K, V> Eq for MapView<'_, K, V>
where
    K: Element,
    V: Element,
{
}

impl<K, V> PartialEq for MapView<'_, K, V>
where
    K: Element,
    V: Element,
{
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Native(a), Self::Native(b)) => a == b,
            (Self::Native(a), Self::Encoded(b)) | (Self::Encoded(b), Self::Native(a)) => {
                if a.len() != b.len() {
                    return false;
                }
                for ((key, value), (key_ref, value_ref)) in a.iter().zip(b.iter()) {
                    if !key.eq_element(key_ref) || !value.eq_element(value_ref) {
                        return false;
                    }
                }
                true
            }
            (Self::Encoded(a), Self::Encoded(b)) => a == b,
        }
    }
}

impl<'a, K, V> MapView<'a, K, V>
where
    K: Element,
    V: Element,
{
    //! Properties

    /// Gets the number of entries.
    #[must_use]
    pub fn len(&self) -> usize {
        match self {
            Self::Native(native) => native.len(),
            Self::Encoded(encoded) => encoded.len(),
        }
    }

    /// Checks if the map has no entries.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        match self {
            Self::Native(native) => native.is_empty(),
            Self::Encoded(encoded) => encoded.is_empty(),
        }
    }

    /// Checks if the map has an entry for the `key`.
    #[must_use]
    pub fn contains_key<Q>(&self, key: &Q) -> bool
    where
        Q: Lookup<K> + Ord + ?Sized,
        K: Borrow<Q>,
    {
        match self {
            Self::Native(native) => native.contains_key(key),
            Self::Encoded(encoded) => encoded.contains_key(key),
        }
    }

    /// Gets the value of the `key`.
    ///
    /// # Note
    /// - The `key` is any value that finds a key. (ex: a `str` for a `String` key)
    #[must_use]
    pub fn get<Q>(&self, key: &Q) -> Option<V::View<'a>>
    where
        Q: Lookup<K> + Ord + ?Sized,
        K: Borrow<Q>,
    {
        match self {
            Self::Native(native) => native.get(key).map(V::element_view),
            Self::Encoded(encoded) => encoded.get(key).map(V::ref_view),
        }
    }

    /// Gets the iterator of the entries, in the order of their keys.
    pub fn iter(&self) -> MapViewIter<'a, K, V> {
        match self {
            Self::Native(native) => MapViewIter::Native(native.iter()),
            Self::Encoded(encoded) => MapViewIter::Encoded(encoded.iter()),
        }
    }
}

impl<'a, K, V> IntoIterator for MapView<'a, K, V>
where
    K: Element,
    V: Element,
{
    type Item = (K::View<'a>, V::View<'a>);
    type IntoIter = MapViewIter<'a, K, V>;

    fn into_iter(self) -> MapViewIter<'a, K, V> {
        self.iter()
    }
}

impl<K, V> Debug for MapView<'_, K, V>
where
    K: Debug,
    V: Debug,
{
    fn fmt(&self, f: &mut Formatter<'_>) -> core::fmt::Result {
        match self {
            Self::Native(native) => f.debug_tuple("Native").field(native).finish(),
            Self::Encoded(encoded) => f.debug_tuple("Encoded").field(encoded).finish(),
        }
    }
}
