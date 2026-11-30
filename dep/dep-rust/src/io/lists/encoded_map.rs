use crate::DecodeError;
use crate::io::{ArrayElements, Element, EncodedList, MapIter};
use crate::io::{check_len, decode_u32_unchecked};
use std::borrow::Borrow;
use std::cmp::Ordering;
use std::collections::BTreeMap;
use std::fmt::{Debug, Formatter};
use std::hash::{Hash, Hasher};
use std::marker::PhantomData;

/// An encoded map.
///
/// # Note
/// - A map is the offset where its keys end, then its keys as a list & its values.
/// - The values are stored like an array as long as the keys, so only the keys have a count.
/// - The keys are strictly increasing, so a value is found by a binary search.
/// - A map has one encoding, so two maps are equal when their bytes are.
pub struct EncodedMap<'a, K, V> {
    bytes: &'a [u8],
    entry: PhantomData<(K, V)>,
}

impl<K, V> EncodedMap<'_, K, V>
where
    K: Element,
    V: Element,
{
    //! Validation

    /// The size of the offset where the keys end.
    const KEYS_END_SIZE: usize = 4;

    /// Validates the `bytes` of a map.
    ///
    /// # Errors
    /// Returns an error if the `bytes` are not a valid encoding.
    pub fn validate(bytes: &[u8]) -> Result<(), DecodeError> {
        Self::validate_with(
            bytes,
            EncodedList::<K>::validate,
            |values: &[u8], count: usize| ArrayElements::<V>::new(values, count).validate(),
        )
    }

    /// Validates the `bytes` of a map, with the `levels` that are left for each key & value.
    ///
    /// # Note
    /// - A map isn't a level, so its keys & values have the `levels` of what holds it.
    ///
    /// # Errors
    /// - The `bytes` are not a valid encoding.
    /// - A key or a value needs more than the `levels`.
    pub fn validate_nested(bytes: &[u8], levels: usize) -> Result<(), DecodeError> {
        Self::validate_with(
            bytes,
            |keys: &[u8]| EncodedList::<K>::validate_nested(keys, levels),
            |values: &[u8], count: usize| {
                ArrayElements::<V>::new(values, count).validate_nested(levels)
            },
        )
    }

    /// Validates the `bytes` of a map with the `validate_keys` & the `validate_values` functions.
    ///
    /// # Note
    /// - The `validate_keys` function validates the list of the keys.
    /// - The `validate_values` function validates the count of the values.
    fn validate_with<F, G>(
        bytes: &[u8],
        validate_keys: F,
        validate_values: G,
    ) -> Result<(), DecodeError>
    where
        F: FnOnce(&[u8]) -> Result<(), DecodeError>,
        G: FnOnce(&[u8], usize) -> Result<(), DecodeError>,
    {
        if bytes.is_empty() {
            return Ok(());
        }
        check_len(bytes, Self::KEYS_END_SIZE)?;
        let keys_end: usize = unsafe { decode_u32_unchecked(bytes, 0) } as usize;
        if keys_end <= Self::KEYS_END_SIZE || keys_end > bytes.len() {
            return Err(DecodeError::InvalidMap);
        }
        let keys: &[u8] = &bytes[Self::KEYS_END_SIZE..keys_end];
        validate_keys(keys)?;
        let keys: EncodedList<'_, K> = unsafe { EncodedList::new_unchecked(keys) };
        validate_values(&bytes[keys_end..], keys.len())?;
        for index in 1..keys.len() {
            let (previous, key): (K::Ref<'_>, K::Ref<'_>) =
                unsafe { (keys.get_unchecked(index - 1), keys.get_unchecked(index)) };
            if K::cmp_refs(previous, key) != Ordering::Less {
                return Err(DecodeError::InvalidMap);
            }
        }
        Ok(())
    }
}

impl<'a, K, V> EncodedMap<'a, K, V>
where
    K: Element,
    V: Element,
{
    //! Construction

    /// Creates a new ref with the `bytes`.
    ///
    /// # Errors
    /// Returns an error if the `bytes` are not a valid encoding.
    pub fn new(bytes: &'a [u8]) -> Result<Self, DecodeError> {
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
    #[must_use]
    pub const unsafe fn new_unchecked(bytes: &'a [u8]) -> Self {
        Self {
            bytes,
            entry: PhantomData,
        }
    }
}

impl<K, V> Copy for EncodedMap<'_, K, V> {}

impl<K, V> Clone for EncodedMap<'_, K, V> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<K, V> Eq for EncodedMap<'_, K, V> {}

impl<K, V> PartialEq for EncodedMap<'_, K, V> {
    fn eq(&self, other: &Self) -> bool {
        self.bytes == other.bytes
    }
}

impl<K, V> Hash for EncodedMap<'_, K, V> {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.bytes.hash(state);
    }
}

impl<'a, K, V> EncodedMap<'a, K, V>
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
    #[must_use]
    pub fn keys(&self) -> EncodedList<'a, K> {
        if self.bytes.is_empty() {
            return unsafe { EncodedList::new_unchecked(self.bytes) };
        }
        unsafe {
            let keys_end: usize = decode_u32_unchecked(self.bytes, 0) as usize;
            EncodedList::new_unchecked(self.bytes.get_unchecked(Self::KEYS_END_SIZE..keys_end))
        }
    }

    /// Gets the values, in the order of their keys.
    ///
    /// # Note
    /// - The values are stored like an array of the number of keys.
    pub(crate) fn values(&self) -> ArrayElements<'a, V> {
        if self.bytes.is_empty() {
            return ArrayElements::new(self.bytes, 0);
        }
        unsafe {
            let keys_end: usize = decode_u32_unchecked(self.bytes, 0) as usize;
            ArrayElements::new(self.bytes.get_unchecked(keys_end..), self.len())
        }
    }
}

impl<'a, K, V> EncodedMap<'a, K, V>
where
    K: Element,
    V: Element,
{
    //! Entries

    /// Gets the value of the `key`.
    ///
    /// # Note
    /// - A key that is ordered by its encoded bytes is encoded once, & then found by its bytes.
    /// - So the key isn't encoded again for each key it is compared to.
    #[must_use]
    pub fn get(&self, key: &K) -> Option<V::Ref<'a>> {
        if K::IS_ORDERED_BY_BYTES {
            return self.get_by_encoded(key);
        }
        self.find(|probe: K::Ref<'a>| key.cmp_element(probe).reverse())
    }

    /// Gets the value of the `key`, by encoding the key & finding its bytes.
    ///
    /// # Note
    /// - A key that can't be encoded isn't a key of an encoded map.
    fn get_by_encoded(&self, key: &K) -> Option<V::Ref<'a>> {
        let mut encoded: Vec<u8> = vec![0; key.element_len().ok()?];
        unsafe { key.encode_element_unchecked(encoded.as_mut_slice()) };
        self.get_by_ref(unsafe { K::read_element_unchecked(encoded.as_slice()) })
    }

    /// Gets the value of the read `key`.
    #[must_use]
    pub fn get_by_ref(&self, key: K::Ref<'_>) -> Option<V::Ref<'a>> {
        self.find(|probe: K::Ref<'a>| K::cmp_refs(probe, key))
    }

    /// Gets the value of the `key`, which a read key borrows as. (ex: a `&str` for a `String` key)
    #[must_use]
    pub fn get_borrowed<Q>(&self, key: &Q) -> Option<V::Ref<'a>>
    where
        Q: Ord + ?Sized,
        K::Ref<'a>: Borrow<Q>,
    {
        self.find(|probe: K::Ref<'a>| probe.borrow().cmp(key))
    }

    /// Finds the value of the key that the `compare` function says is equal, by a binary search.
    /// The function compares a key of the map to the key to find.
    fn find<F>(&self, compare: F) -> Option<V::Ref<'a>>
    where
        F: Fn(K::Ref<'a>) -> Ordering,
    {
        let keys: EncodedList<'a, K> = self.keys();
        let (mut low, mut high): (usize, usize) = (0, keys.len());
        while low < high {
            let middle: usize = low + (high - low) / 2;
            match compare(unsafe { keys.get_unchecked(middle) }) {
                Ordering::Less => low = middle + 1,
                Ordering::Greater => high = middle,
                Ordering::Equal => return Some(unsafe { self.values().read_unchecked(middle) }),
            }
        }
        None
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

impl<'a, K, V> IntoIterator for EncodedMap<'a, K, V>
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

impl<K, V> Debug for EncodedMap<'_, K, V> {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("EncodedMap")
            .field("bytes", &self.bytes)
            .finish()
    }
}
