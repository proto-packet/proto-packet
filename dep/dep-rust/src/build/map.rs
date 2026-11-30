use crate::DecodeError;
use crate::build::Source;
use crate::io::{
    MAX_NESTED_LEVELS, array_elements_len_nested, elements_len_nested,
    encode_array_elements_unchecked, encode_elements_unchecked, encode_end_unchecked, most_levels,
};
use std::borrow::Borrow;
use std::collections::BTreeMap;
use std::fmt::{Debug, Formatter};
use std::marker::PhantomData;
use std::ptr::NonNull;

/// A map of a builder, which is written from the sources of its keys & its values.
///
/// # Note
/// - A map is a slice of the entries, a borrow of a `BTreeMap`, or a mapped map of the program.
/// - A mapped map is the map of the program with a function that maps each entry to its sources.
/// - A slice & a mapped map aren't collected first, so their keys must be in order.
/// - The keys of `[("a", one), ("b", two)]` are in order.
/// - A key is in the order of its type: the order of a native key, & of the text of a `&str`.
/// - Keys that aren't each before the next are an error when the map is written.
#[must_use]
pub struct Map<'a, K, V> {
    entries: Entries<'a, K, V>,
}

/// The entries of a [Map].
enum Entries<'a, K, V> {
    /// A slice of the entries, in the order of their keys.
    Slice(&'a [(K, V)]),

    /// A borrow of a map.
    Tree(&'a BTreeMap<K, V>),

    /// The map of the program, mapped to the sources of its entries.
    Mapped(Mapped<'a, K, V>),
}

/// The map of the program with the functions that write it.
///
/// # Note
/// - The functions know the types of the entries & of the function that maps them.
struct Mapped<'a, K, V> {
    map: *const (),
    len: usize,
    entries_len: unsafe fn(*const (), usize) -> Result<usize, DecodeError>,
    encode_entries: unsafe fn(*const (), &mut [u8], usize) -> usize,
    marker: PhantomData<&'a (K, V)>,
}

impl<'a, K, V> Map<'a, K, V> {
    //! Construction

    /// Creates the map of the `map` of the program, where `map_entry` gives each entry its sources.
    ///
    /// # Note
    /// - The `map_entry` function can't capture anything, since the map only keeps its type.
    /// - A capture is an error when the code is built, but not when it is only checked.
    /// - So `map_entry` is like `|key: &String, value: &String| (key.as_str(), value.as_str())`.
    /// - The entries are mapped twice when the map is written, for the length & the bytes.
    #[inline]
    pub fn mapped<KP, VP, F>(map: &'a BTreeMap<KP, VP>, map_entry: F) -> Self
    where
        K: Source + Ord,
        V: Source,
        KP: Sync + 'a,
        VP: Sync + 'a,
        F: Fn(&'a KP, &'a VP) -> (K, V) + Sync + 'a,
    {
        const {
            assert!(
                size_of::<F>() == 0 && !std::mem::needs_drop::<F>(),
                "the function of a mapped map can't capture anything"
            )
        };

        // The function has no size, so a borrow of it is made from nothing when the map is
        // written. Forgetting it keeps that value alive. (like a leaked `Box` of no size)
        std::mem::forget(map_entry);
        Self {
            entries: Entries::Mapped(Mapped {
                map: std::ptr::from_ref(map).cast::<()>(),
                len: map.len(),
                entries_len: Mapped::<'a, K, V>::entries_len::<KP, VP, F>,
                encode_entries: Mapped::<'a, K, V>::encode_entries::<KP, VP, F>,
                marker: PhantomData,
            }),
        }
    }
}

impl<'a, K, V> From<&'a [(K, V)]> for Map<'a, K, V> {
    #[inline]
    fn from(entries: &'a [(K, V)]) -> Self {
        Self {
            entries: Entries::Slice(entries),
        }
    }
}

impl<'a, K, V, const N: usize> From<&'a [(K, V); N]> for Map<'a, K, V> {
    #[inline]
    fn from(entries: &'a [(K, V); N]) -> Self {
        Self::from(entries.as_slice())
    }
}

impl<'a, K, V> From<&'a Vec<(K, V)>> for Map<'a, K, V> {
    #[inline]
    fn from(entries: &'a Vec<(K, V)>) -> Self {
        Self::from(entries.as_slice())
    }
}

impl<'a, K, V> From<&'a BTreeMap<K, V>> for Map<'a, K, V> {
    #[inline]
    fn from(map: &'a BTreeMap<K, V>) -> Self {
        Self {
            entries: Entries::Tree(map),
        }
    }
}

impl<K, V> Default for Map<'_, K, V> {
    #[inline]
    fn default() -> Self {
        Self {
            entries: Entries::Slice(&[]),
        }
    }
}

impl<K, V> Copy for Map<'_, K, V> {}

impl<K, V> Clone for Map<'_, K, V> {
    #[inline]
    fn clone(&self) -> Self {
        *self
    }
}

impl<K, V> Copy for Mapped<'_, K, V> {}

impl<K, V> Clone for Mapped<'_, K, V> {
    #[inline]
    fn clone(&self) -> Self {
        *self
    }
}

// SAFETY: A mapped map is a borrow of a map of the program that is `Sync`, with a function of no
// size that is `Sync`, so it can be sent & shared like a borrow of them.
unsafe impl<K, V> Send for Map<'_, K, V>
where
    K: Sync,
    V: Sync,
{
}

// SAFETY: See the `Send` impl.
unsafe impl<K, V> Sync for Map<'_, K, V>
where
    K: Sync,
    V: Sync,
{
}

impl<K, V> Copy for Entries<'_, K, V> {}

impl<K, V> Clone for Entries<'_, K, V> {
    #[inline]
    fn clone(&self) -> Self {
        *self
    }
}

impl<K, V> Map<'_, K, V> {
    //! Properties

    /// Gets the number of entries.
    #[must_use]
    pub fn len(&self) -> usize {
        match self.entries {
            Entries::Slice(entries) => entries.len(),
            Entries::Tree(map) => map.len(),
            Entries::Mapped(mapped) => mapped.len,
        }
    }

    /// Checks if there are no entries.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

impl<K, V> Map<'_, K, V>
where
    K: Source + Ord,
    V: Source,
{
    //! Encoding

    /// Gets the encoded length, with every level left for each key & value.
    ///
    /// # Errors
    /// - A key or a value can't be encoded.
    /// - The keys of a slice aren't in order.
    /// - The keys would end past `u32::MAX` bytes.
    /// - Variable-size values would be more than `u32::MAX` bytes.
    #[inline]
    pub(crate) fn encoded_len(&self) -> Result<usize, DecodeError> {
        self.encoded_len_nested(MAX_NESTED_LEVELS)
    }

    /// Gets the encoded length, with the `levels` that are left for each key & value.
    ///
    /// # Note
    /// - A map isn't a level, so its keys & values have the `levels` of what holds it.
    ///
    /// # Errors
    /// - A key or a value can't be encoded or needs more than the `levels`.
    /// - The keys of a slice aren't in order.
    /// - The keys would end past `u32::MAX` bytes.
    /// - Variable-size values would be more than `u32::MAX` bytes.
    pub(crate) fn encoded_len_nested(&self, levels: usize) -> Result<usize, DecodeError> {
        match self.entries {
            Entries::Slice(entries) => {
                let is_ordered: bool = entries
                    .windows(2)
                    .all(|pair: &[(K, V)]| pair[0].0 < pair[1].0);
                if !is_ordered {
                    return Err(DecodeError::InvalidMap);
                }
                entries_len_nested::<K, V, _, _>(
                    entries.iter().map(|(key, _): &(K, V)| key),
                    entries.iter().map(|(_, value): &(K, V)| value),
                    levels,
                )
            }
            Entries::Tree(map) => {
                entries_len_nested::<K, V, _, _>(map.keys(), map.values(), levels)
            }
            Entries::Mapped(mapped) => unsafe { (mapped.entries_len)(mapped.map, levels) },
        }
    }

    /// Writes the map at the `offset`. Returns the offset after it.
    ///
    /// # Note
    /// - An empty map is written as nothing.
    ///
    /// # Safety
    /// - The encoding of the map must be within the `bytes`.
    /// - The length of the encoding must be one that [Self::encoded_len] gives.
    pub(crate) unsafe fn encode_unchecked(&self, bytes: &mut [u8], offset: usize) -> usize {
        match self.entries {
            Entries::Slice(entries) => unsafe {
                encode_entries_unchecked::<K, V, _, _>(
                    entries.iter().map(|(key, _): &(K, V)| key),
                    entries.iter().map(|(_, value): &(K, V)| value),
                    bytes,
                    offset,
                )
            },
            Entries::Tree(map) => unsafe {
                encode_entries_unchecked::<K, V, _, _>(map.keys(), map.values(), bytes, offset)
            },
            Entries::Mapped(mapped) => unsafe {
                (mapped.encode_entries)(mapped.map, bytes, offset)
            },
        }
    }
}

impl<'a, K, V> Mapped<'a, K, V>
where
    K: Source + Ord,
    V: Source,
{
    //! Mapped Entries

    /// Gets the map of the program & the function that maps its entries.
    ///
    /// # Safety
    /// - The `map` must be a `BTreeMap<KP, VP>` that is borrowed for `'a`.
    /// - `F` must have no size, & a value of `F` must have been forgotten.
    /// - So a borrow of a value of `F` is valid.
    #[inline(always)]
    unsafe fn parts<KP, VP, F>(map: *const ()) -> (&'a BTreeMap<KP, VP>, &'a F)
    where
        KP: 'a,
        VP: 'a,
        F: 'a,
    {
        debug_assert!(size_of::<F>() == 0);

        let map: &'a BTreeMap<KP, VP> = unsafe { &*map.cast::<BTreeMap<KP, VP>>() };
        let map_entry: &'a F = unsafe { NonNull::<F>::dangling().as_ref() };
        (map, map_entry)
    }

    /// Gets the encoded length of the mapped `map`, with the `levels` left for each key & value.
    ///
    /// # Errors
    /// Returns an error if the mapped keys aren't in order, or if the map can't be encoded.
    ///
    /// # Safety
    /// The `map` & `F` must be valid for [Self::parts].
    unsafe fn entries_len<KP, VP, F>(map: *const (), levels: usize) -> Result<usize, DecodeError>
    where
        KP: 'a,
        VP: 'a,
        F: Fn(&'a KP, &'a VP) -> (K, V) + 'a,
    {
        let (map, map_entry): (&'a BTreeMap<KP, VP>, &'a F) = unsafe { Self::parts(map) };
        let mut keys = map
            .iter()
            .map(|(key, value): (&KP, &VP)| map_entry(key, value).0);
        if let Some(mut previous) = keys.next() {
            for key in keys {
                if previous >= key {
                    return Err(DecodeError::InvalidMap);
                }
                previous = key;
            }
        }
        entries_len_nested::<K, V, _, _>(
            map.iter()
                .map(|(key, value): (&KP, &VP)| map_entry(key, value).0),
            map.iter()
                .map(|(key, value): (&KP, &VP)| map_entry(key, value).1),
            levels,
        )
    }

    /// Writes the mapped `map` at the `offset`. Returns the offset after it.
    ///
    /// # Safety
    /// - The `map` & `F` must be valid for [Self::parts].
    /// - The encoding of the map must be within the `bytes`.
    /// - The length of the encoding must be one that [Self::entries_len] gives.
    unsafe fn encode_entries<KP, VP, F>(map: *const (), bytes: &mut [u8], offset: usize) -> usize
    where
        KP: 'a,
        VP: 'a,
        F: Fn(&'a KP, &'a VP) -> (K, V) + 'a,
    {
        let (map, map_entry): (&'a BTreeMap<KP, VP>, &'a F) = unsafe { Self::parts(map) };
        unsafe {
            encode_entries_unchecked::<K, V, _, _>(
                map.iter()
                    .map(|(key, value): (&KP, &VP)| map_entry(key, value).0),
                map.iter()
                    .map(|(key, value): (&KP, &VP)| map_entry(key, value).1),
                bytes,
                offset,
            )
        }
    }
}

/// The size of the offset where the keys of a map end.
const KEYS_END_SIZE: usize = 4;

/// Gets the encoded length of the map of the `keys` & the `values`.
///
/// # Note
/// - The `values` are in the order of the `keys`.
/// - Each key & value has the `levels` that are left.
/// - A map without entries has no bytes.
///
/// # Errors
/// - A key or a value can't be encoded or needs more than the `levels`.
/// - The keys would end past `u32::MAX` bytes.
/// - Variable-size values would be more than `u32::MAX` bytes.
pub(crate) fn entries_len_nested<K, V, IK, IV>(
    keys: IK,
    values: IV,
    levels: usize,
) -> Result<usize, DecodeError>
where
    K: Source,
    V: Source,
    IK: ExactSizeIterator,
    IK::Item: Borrow<K>,
    IV: ExactSizeIterator,
    IV::Item: Borrow<V>,
{
    if keys.len() == 0 {
        return Ok(0);
    }
    let keys_end: usize = elements_len_nested::<K, _>(keys, levels)?
        .checked_add(KEYS_END_SIZE)
        .filter(|keys_end: &usize| *keys_end <= u32::MAX as usize)
        .ok_or(DecodeError::TooLarge)?;
    keys_end
        .checked_add(array_elements_len_nested::<V, _>(values, levels)?)
        .ok_or(DecodeError::TooLarge)
}

/// Writes the map of the `keys` & the `values` at the `offset`. Returns the offset after it.
///
/// # Note
/// - The `values` are in the order of the `keys`.
/// - A map is the offset where its keys end, then its keys as a list & its values.
/// - The values are stored like an array as long as the keys, so they have no count of their own.
///
/// # Safety
/// - The encoding of the map must be within the `bytes`.
/// - The length of the encoding must be one that [entries_len_nested] gives.
pub(crate) unsafe fn encode_entries_unchecked<K, V, IK, IV>(
    keys: IK,
    values: IV,
    bytes: &mut [u8],
    offset: usize,
) -> usize
where
    K: Source,
    V: Source,
    IK: ExactSizeIterator,
    IK::Item: Borrow<K>,
    IV: ExactSizeIterator,
    IV::Item: Borrow<V>,
{
    if keys.len() == 0 {
        return offset;
    }
    let keys_end: usize =
        unsafe { encode_elements_unchecked::<K, _>(keys, bytes, offset + KEYS_END_SIZE) };
    unsafe { encode_end_unchecked(keys_end - offset, bytes, offset) };
    unsafe { encode_array_elements_unchecked::<V, _>(values, bytes, keys_end) }
}

impl<K, V> Source for Map<'_, K, V>
where
    K: Source + Ord,
    V: Source,
{
    const SIZE: Option<usize> = None;

    const LEVELS: Option<usize> = most_levels(K::LEVELS, V::LEVELS);

    #[inline]
    fn source_len(&self) -> Result<usize, DecodeError> {
        self.encoded_len()
    }

    #[inline]
    fn source_len_nested(&self, levels: usize) -> Result<usize, DecodeError> {
        self.encoded_len_nested(levels)
    }

    #[inline]
    unsafe fn encode_source_unchecked(&self, target: &mut [u8]) -> usize {
        unsafe { self.encode_unchecked(target, 0) }
    }
}

impl<K, V> Debug for Map<'_, K, V>
where
    K: Debug,
    V: Debug,
{
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        match self.entries {
            Entries::Slice(entries) => f
                .debug_map()
                .entries(entries.iter().map(|(key, value): &(K, V)| (key, value)))
                .finish(),
            Entries::Tree(map) => Debug::fmt(map, f),
            Entries::Mapped(mapped) => f
                .debug_struct("Map")
                .field("len", &mapped.len)
                .finish_non_exhaustive(),
        }
    }
}
