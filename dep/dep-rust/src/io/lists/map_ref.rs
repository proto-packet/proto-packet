use crate::Error;
use crate::io::{ArrayElements, Element, EncodedEndList, ListRef, Lookup, MapIter, MapValuesIter};
use crate::support::{check_len, decode_u32_unchecked};
use alloc::collections::BTreeMap;
use core::cmp::Ordering;
use core::fmt::{Debug, Formatter};
use core::hash::{Hash, Hasher};
use core::marker::PhantomData;

/// An encoded map.
///
/// # Note
/// - A map is the offset where its keys end, then its keys as a list and its values.
/// - The values are stored like an array as long as the keys, so only the keys have a count.
/// - The keys are strictly increasing, so a value is found by a binary search.
/// - A map has one encoding, so two maps are equal when their bytes are.
#[must_use]
pub struct MapRef<'a, K, V> {
    bytes: &'a [u8],
    entry: PhantomData<fn() -> (K, V)>,
}

impl<K, V> MapRef<'_, K, V>
where
    K: Element,
    V: Element,
{
    //! Layout

    /// The size of the offset where the keys end.
    pub(crate) const KEYS_END_SIZE: usize = EncodedEndList::END_SIZE;
}

impl<K, V> MapRef<'_, K, V>
where
    K: Element,
    V: Element,
{
    //! Validation

    /// Validates the `bytes` of a map.
    ///
    /// # Errors
    /// Returns an error if the `bytes` are not a valid encoding.
    pub fn validate(bytes: &[u8]) -> Result<(), Error> {
        Self::validate_with(
            bytes,
            ListRef::<K>::validate,
            |values: &[u8], count: usize| ArrayElements::<V>::new(values, count).validate(),
        )
    }

    /// Validates the `bytes` of a map, with the `levels` that are left for each key and value.
    ///
    /// # Note
    /// - A map isn't a level, so its keys and values have the `levels` of what holds it.
    ///
    /// # Errors
    /// - The `bytes` are not a valid encoding.
    /// - A key or a value needs more than the `levels`.
    pub fn validate_nested(bytes: &[u8], levels: usize) -> Result<(), Error> {
        Self::validate_with(
            bytes,
            |keys: &[u8]| ListRef::<K>::validate_nested(keys, levels),
            |values: &[u8], count: usize| {
                ArrayElements::<V>::new(values, count).validate_nested(levels)
            },
        )
    }

    /// Validates the `bytes` of a map with the `validate_keys` and the `validate_values` functions.
    ///
    /// # Note
    /// - The `validate_keys` function validates the list of the keys.
    /// - The `validate_values` function validates the values, given their count.
    fn validate_with<F, G>(bytes: &[u8], validate_keys: F, validate_values: G) -> Result<(), Error>
    where
        F: FnOnce(&[u8]) -> Result<(), Error>,
        G: FnOnce(&[u8], usize) -> Result<(), Error>,
    {
        if bytes.is_empty() {
            return Ok(());
        }
        check_len(bytes, Self::KEYS_END_SIZE)?;
        let keys_end: usize = unsafe { decode_u32_unchecked(bytes, 0) } as usize;
        if keys_end <= Self::KEYS_END_SIZE || keys_end > bytes.len() {
            return Err(Error::InvalidMap);
        }
        let keys: &[u8] = &bytes[Self::KEYS_END_SIZE..keys_end];
        validate_keys(keys)?;
        let keys: ListRef<'_, K> = unsafe { ListRef::new_unchecked(keys) };
        validate_values(&bytes[keys_end..], keys.len())?;
        if keys.is_strictly_increasing() {
            Ok(())
        } else {
            Err(Error::InvalidMap)
        }
    }
}

impl<'a, K, V> MapRef<'a, K, V>
where
    K: Element,
    V: Element,
{
    //! Construction

    /// Creates a new ref with the `bytes`.
    ///
    /// # Errors
    /// Returns an error if the `bytes` are not a valid encoding.
    pub fn new(bytes: &'a [u8]) -> Result<Self, Error> {
        Self::validate(bytes)?;
        Ok(Self {
            bytes,
            entry: PhantomData,
        })
    }

    /// Creates a new ref with the `bytes`, without validating them.
    ///
    /// # Safety
    /// The `bytes` must be a valid encoding.
    pub const unsafe fn new_unchecked(bytes: &'a [u8]) -> Self {
        Self {
            bytes,
            entry: PhantomData,
        }
    }
}

impl<K, V> Copy for MapRef<'_, K, V> {}

impl<K, V> Clone for MapRef<'_, K, V> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<K, V> Eq for MapRef<'_, K, V> {}

impl<K, V> PartialEq for MapRef<'_, K, V> {
    fn eq(&self, other: &Self) -> bool {
        self.bytes == other.bytes
    }
}

impl<K, V> Default for MapRef<'_, K, V> {
    #[inline]
    fn default() -> Self {
        Self {
            bytes: &[],
            entry: PhantomData,
        }
    }
}

impl<K, V> AsRef<[u8]> for MapRef<'_, K, V> {
    #[inline]
    fn as_ref(&self) -> &[u8] {
        self.bytes
    }
}

impl<K, V> Ord for MapRef<'_, K, V>
where
    K: Element,
    V: Element,
{
    fn cmp(&self, other: &Self) -> Ordering {
        <BTreeMap<K, V> as Element>::cmp_refs(*self, *other)
    }
}

impl<K, V> PartialOrd for MapRef<'_, K, V>
where
    K: Element,
    V: Element,
{
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl<K, V> Hash for MapRef<'_, K, V> {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.bytes.hash(state);
    }
}

impl<'a, K, V> MapRef<'a, K, V>
where
    K: Element,
    V: Element,
{
    //! Properties

    /// Gets the encoded bytes.
    #[must_use]
    pub const fn as_bytes(&self) -> &'a [u8] {
        self.bytes
    }

    /// Gets the number of entries.
    #[must_use]
    pub fn len(&self) -> usize {
        self.keys().len()
    }

    /// Checks if the map has no entries.
    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.bytes.is_empty()
    }

    /// Gets the keys, which are strictly increasing.
    pub fn keys(&self) -> ListRef<'a, K> {
        if self.bytes.is_empty() {
            return unsafe { ListRef::new_unchecked(self.bytes) };
        }
        unsafe {
            let keys_end: usize = decode_u32_unchecked(self.bytes, 0) as usize;
            ListRef::new_unchecked(self.bytes.get_unchecked(Self::KEYS_END_SIZE..keys_end))
        }
    }

    /// Gets the values as an iterator in the order of their keys.
    pub fn values(&self) -> MapValuesIter<'a, V> {
        MapValuesIter::new(*self)
    }

    /// Gets the value elements in the order of their keys.
    ///
    /// # Note
    /// - The values are stored like an array of the number of keys.
    pub(crate) fn value_elements(&self) -> ArrayElements<'a, V> {
        if self.bytes.is_empty() {
            return ArrayElements::new(self.bytes, 0);
        }
        unsafe {
            let keys_end: usize = decode_u32_unchecked(self.bytes, 0) as usize;
            ArrayElements::new(self.bytes.get_unchecked(keys_end..), self.len())
        }
    }
}

impl<'a, K, V> MapRef<'a, K, V>
where
    K: Element,
    V: Element,
{
    //! Entries

    /// Checks if the map has an entry for the `key`.
    #[must_use]
    pub fn contains_key<Q>(&self, key: &Q) -> bool
    where
        Q: Lookup<K> + ?Sized,
    {
        key.index_in(self.keys()).is_some()
    }

    /// Checks if the map has an entry for the read `key`.
    #[must_use]
    pub fn contains_key_ref(&self, key: K::Ref<'_>) -> bool {
        self.keys()
            .search(|probe: K::Ref<'a>| K::cmp_refs(probe, key))
            .is_ok()
    }

    /// Gets the value of the `key`.
    ///
    /// # Note
    /// - The `key` is any value that finds a key. (ex: a `str` for a `String` key)
    #[must_use]
    pub fn get<Q>(&self, key: &Q) -> Option<V::Ref<'a>>
    where
        Q: Lookup<K> + ?Sized,
    {
        let index: usize = key.index_in(self.keys())?;
        debug_assert!(index < self.len());
        Some(unsafe { self.value_elements().read_unchecked(index) })
    }

    /// Gets the value of the read `key`.
    #[must_use]
    pub fn get_by_ref(&self, key: K::Ref<'_>) -> Option<V::Ref<'a>> {
        let index: usize = self
            .keys()
            .search(|probe: K::Ref<'a>| K::cmp_refs(probe, key))
            .ok()?;
        Some(unsafe { self.value_elements().read_unchecked(index) })
    }

    /// Gets the iterator of the entries, in the order of their keys.
    pub fn iter(&self) -> MapIter<'a, K, V> {
        MapIter::new(*self)
    }

    /// Decodes the map.
    #[must_use]
    pub fn decode(&self) -> BTreeMap<K, V> {
        self.iter()
            .map(|(key, value): (K::Ref<'a>, V::Ref<'a>)| {
                (K::decode_element(key), V::decode_element(value))
            })
            .collect()
    }
}

impl<'a, K, V> IntoIterator for MapRef<'a, K, V>
where
    K: Element,
    V: Element,
{
    type Item = (K::Ref<'a>, V::Ref<'a>);
    type IntoIter = MapIter<'a, K, V>;

    fn into_iter(self) -> MapIter<'a, K, V> {
        self.iter()
    }
}

impl<K, V> Debug for MapRef<'_, K, V> {
    fn fmt(&self, f: &mut Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("MapRef")
            .field("bytes", &self.bytes)
            .finish()
    }
}
