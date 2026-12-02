use crate::Error;
use crate::io::{ArrayElements, Element, ListRef, MapRef, SetRef, Source};
use crate::support::{
    FIELD_LEVELS, array_elements_len_nested, elements_len_nested, encode_array_elements_unchecked,
    encode_bool_bit_unchecked, encode_entries_unchecked, encode_sources_unchecked,
    entries_len_nested,
};
use std::cmp::Ordering;
use std::marker::PhantomData;

/// An element of a list, an array, a map or a set that is written again.
///
/// # Note
/// - The element is its encoding or a new value of the type `T`.
enum Edited<'a, T, S> {
    /// The encoded element, as it is in a list.
    Encoded(&'a [u8], PhantomData<T>),

    /// A new value.
    Value(&'a S),
}

impl<'a, T, S> Edited<'a, T, S> {
    //! Construction

    /// Creates the element of the `bytes`.
    const fn encoded(bytes: &'a [u8]) -> Self {
        Self::Encoded(bytes, PhantomData)
    }
}

unsafe impl<T, S> Source for Edited<'_, T, S>
where
    T: Element,
    S: Source<Native = T>,
{
    type Native = T;

    #[inline]
    fn source_len(&self) -> Result<usize, Error> {
        match self {
            Self::Encoded(bytes, _) => Ok(bytes.len()),
            Self::Value(value) => value.source_len(),
        }
    }

    // the levels of a new value are checked before it is written, & an encoded element fits
    #[inline]
    fn source_len_nested(&self, _levels: usize) -> Result<usize, Error> {
        self.source_len()
    }

    #[inline]
    unsafe fn encode_source_unchecked(&self, target: &mut [u8]) -> usize {
        match self {
            Self::Encoded(bytes, _) => {
                unsafe { target.get_unchecked_mut(..bytes.len()) }.copy_from_slice(bytes);
                bytes.len()
            }
            Self::Value(value) => unsafe { value.encode_source_unchecked(target) },
        }
    }
}

/// Checks that the `value` of a field of a value that nothing holds can be encoded.
///
/// # Note
/// - A value that nothing holds is a level, so its fields have one level less.
fn check_value<S>(value: &S) -> Result<(), Error>
where
    S: Source,
{
    value.source_len_nested(FIELD_LEVELS).map(|_: usize| ())
}

/// Encodes the elements of a list, each of the `count` from its encoding or the new value.
fn encode_list<'a, T, S, F>(count: usize, element: F) -> Result<Vec<u8>, Error>
where
    T: Element,
    S: Source<Native = T> + 'a,
    F: Fn(usize) -> Edited<'a, T, S>,
{
    let len: usize =
        elements_len_nested::<Edited<'a, T, S>, _>((0..count).map(&element), FIELD_LEVELS)?;
    let mut bytes: Vec<u8> = vec![0; len];
    let end: usize = unsafe {
        encode_sources_unchecked::<Edited<'a, T, S>, _>((0..count).map(&element), &mut bytes, 0)
    };
    debug_assert_eq!(end, len);
    Ok(bytes)
}

/// Encodes the elements of an array, each of the `count` from its encoding or the new value.
fn encode_array<'a, T, S, F>(count: usize, element: F) -> Result<Vec<u8>, Error>
where
    T: Element,
    S: Source<Native = T> + 'a,
    F: Fn(usize) -> Edited<'a, T, S>,
{
    let elements: Vec<Edited<'a, T, S>> = (0..count).map(element).collect();
    let len: usize =
        array_elements_len_nested::<Edited<'a, T, S>, _>(elements.iter(), FIELD_LEVELS)?;
    let mut bytes: Vec<u8> = vec![0; len];
    let end: usize = unsafe {
        encode_array_elements_unchecked::<Edited<'a, T, S>, _>(elements.iter(), &mut bytes, 0)
    };
    debug_assert_eq!(end, len);
    Ok(bytes)
}

/// Gets the encoded `list` with the element at the `index` set to the `value`.
///
/// # Note
/// - The `list` of the elements `T` is a field of a value that nothing holds.
///
/// # Errors
/// - The `index` is past the last element.
/// - The `value` can't be encoded or needs too many levels.
/// - The list would be too large.
///
/// # Safety
/// The `list` must be valid.
pub unsafe fn list_with_element_unchecked<T, S>(
    list: &[u8],
    index: usize,
    value: &S,
) -> Result<Vec<u8>, Error>
where
    T: Element,
    S: Source<Native = T>,
{
    let list: ListRef<'_, T> = unsafe { ListRef::new_unchecked(list) };
    if index >= list.len() {
        return Err(Error::IndexOutOfRange);
    }
    check_value(value)?;
    encode_list::<T, S, _>(list.len(), |element: usize| {
        if element == index {
            Edited::Value(value)
        } else {
            Edited::encoded(unsafe { list.element_bytes_unchecked(element) })
        }
    })
}

/// Gets the encoded `array` with the element at the `index` set to the `value`.
///
/// # Note
/// - The `array` of the `N` elements `T` is a field of a value that nothing holds.
///
/// # Errors
/// - The `index` is past the last element.
/// - The `value` can't be encoded or needs too many levels.
/// - The array would be too large.
///
/// # Safety
/// The `array` must be valid.
pub unsafe fn array_with_element_unchecked<T, const N: usize, S>(
    array: &[u8],
    index: usize,
    value: &S,
) -> Result<Vec<u8>, Error>
where
    T: Element,
    S: Source<Native = T>,
{
    if index >= N {
        return Err(Error::IndexOutOfRange);
    }
    check_value(value)?;
    let elements: ArrayElements<'_, T> = ArrayElements::new(array, N);
    encode_array::<T, S, _>(N, |element: usize| {
        if element == index {
            Edited::Value(value)
        } else {
            Edited::encoded(unsafe { elements.element_bytes_unchecked(element) })
        }
    })
}

/// Sets the element at the `index` of the fixed-size array at the `offset` to the `value`.
///
/// # Note
/// - The array of the `N` elements `T` is in the `bytes`.
/// - The array is set in place, & its other elements are left as they are.
///
/// # Errors
/// Returns an error if the `index` is past the last element.
///
/// # Safety
/// The array must be within the `bytes`.
pub unsafe fn set_array_element_unchecked<T, const N: usize>(
    bytes: &mut [u8],
    offset: usize,
    index: usize,
    value: T,
) -> Result<(), Error>
where
    T: Element,
{
    const {
        assert!(
            T::SIZE.is_some(),
            "the elements of the array must be of a fixed size"
        )
    };

    if index >= N {
        return Err(Error::IndexOutOfRange);
    }
    if T::IS_BIT {
        let mut byte: [u8; 1] = [0];
        unsafe { value.encode_source_unchecked(byte.as_mut_slice()) };
        let (byte_index, bit): (usize, u8) = (offset + index / 8, (index % 8) as u8);
        unsafe { encode_bool_bit_unchecked(byte[0] != 0, bytes, byte_index, bit) };
    } else {
        let size: usize = T::SIZE.unwrap_or(0);
        let start: usize = offset + index * size;
        let target: &mut [u8] = unsafe { bytes.get_unchecked_mut(start..start + size) };
        unsafe { value.encode_source_unchecked(target) };
    }
    Ok(())
}

/// Finds the `key` in the `map`. Gets its index, or the index where it would be.
fn find_key<K, V>(map: MapRef<'_, K, V>, key: &K) -> Result<usize, usize>
where
    K: Element,
    V: Element,
{
    map.keys()
        .search(|probe: K::Ref<'_>| key.cmp_element(probe).reverse())
}

/// Encodes the `map` with its entry at the `index` changed.
///
/// # Note
/// - The `map` is a field of a value that nothing holds.
/// - The `entry` replaces the entry at the `index`, or is inserted there when it `is_new`.
/// - No `entry` removes the entry at the `index`.
fn encode_map<K, V, S>(
    map: MapRef<'_, K, V>,
    index: usize,
    entry: Option<(&K, &S)>,
    is_new: bool,
) -> Result<Vec<u8>, Error>
where
    K: Element,
    V: Element,
    S: Source<Native = V>,
{
    let entries: Vec<EditedEntry<'_, K, V, S>> = edited_entries(map, index, entry, is_new);
    let keys = || {
        entries
            .iter()
            .map(|(key, _): &EditedEntry<'_, K, V, S>| key)
    };
    let values = || {
        entries
            .iter()
            .map(|(_, value): &EditedEntry<'_, K, V, S>| value)
    };
    let len: usize = entries_len_nested::<Edited<'_, K, K>, Edited<'_, V, S>, _, _>(
        keys(),
        values(),
        FIELD_LEVELS,
    )?;
    let mut bytes: Vec<u8> = vec![0; len];
    let end: usize = unsafe {
        encode_entries_unchecked::<Edited<'_, K, K>, Edited<'_, V, S>, _, _>(
            keys(),
            values(),
            &mut bytes,
            0,
        )
    };
    debug_assert_eq!(end, len);
    Ok(bytes)
}

/// An entry of a map that is written again.
type EditedEntry<'a, K, V, S> = (Edited<'a, K, K>, Edited<'a, V, S>);

/// Gets the entries of the `map` with its entry at the `index` changed. (see [encode_map])
fn edited_entries<'a, K, V, S>(
    map: MapRef<'a, K, V>,
    index: usize,
    entry: Option<(&'a K, &'a S)>,
    is_new: bool,
) -> Vec<EditedEntry<'a, K, V, S>>
where
    K: Element,
    V: Element,
    S: Source<Native = V>,
{
    let keys: ListRef<'a, K> = map.keys();
    let values: ArrayElements<'a, V> = map.values();
    let mut entries: Vec<EditedEntry<'a, K, V, S>> = Vec::with_capacity(keys.len() + 1);
    for old in 0..keys.len() {
        if old == index {
            if let Some((key, value)) = entry {
                entries.push((Edited::Value(key), Edited::Value(value)));
            }
            if !is_new {
                continue;
            }
        }
        entries.push(unsafe {
            (
                Edited::encoded(keys.element_bytes_unchecked(old)),
                Edited::encoded(values.element_bytes_unchecked(old)),
            )
        });
    }
    if let (true, Some((key, value))) = (index == keys.len(), entry) {
        entries.push((Edited::Value(key), Edited::Value(value)));
    }
    entries
}

/// Gets the encoded `map` with the `key` set to the `value`.
///
/// # Note
/// - The `map` of the keys `K` & the values `V` is a field of a value that nothing holds.
/// - A key that isn't in the map is added in the order of the keys.
///
/// # Errors
/// - The `key` or the `value` can't be encoded or needs too many levels.
/// - The map would be too large.
///
/// # Safety
/// The `map` must be valid.
pub unsafe fn map_with_entry_unchecked<K, V, S>(
    map: &[u8],
    key: &K,
    value: &S,
) -> Result<Vec<u8>, Error>
where
    K: Element,
    V: Element,
    S: Source<Native = V>,
{
    check_value(key)?;
    check_value(value)?;
    let map: MapRef<'_, K, V> = unsafe { MapRef::new_unchecked(map) };
    match find_key(map, key) {
        Ok(index) => encode_map(map, index, Some((key, value)), false),
        Err(index) => encode_map(map, index, Some((key, value)), true),
    }
}

/// Gets the encoded `map` without the entry of the `key`.
///
/// Gets `None` if the `key` isn't in the map.
///
/// # Note
/// - The `map` of the keys `K` & the values `V` is a field of a value that nothing holds.
///
/// # Errors
/// Returns an error if the map can't be encoded again.
///
/// # Safety
/// The `map` must be valid.
pub unsafe fn map_without_entry_unchecked<K, V>(
    map: &[u8],
    key: &K,
) -> Result<Option<Vec<u8>>, Error>
where
    K: Element,
    V: Element,
{
    let map: MapRef<'_, K, V> = unsafe { MapRef::new_unchecked(map) };
    match find_key(map, key) {
        Ok(index) => encode_map::<K, V, V>(map, index, None, false).map(Some),
        Err(_) => Ok(None),
    }
}

/// Finds the `element` in the `set`. Gets its index, or the index where it would be.
fn find_element<T>(set: SetRef<'_, T>, element: &T) -> Result<usize, usize>
where
    T: Element,
{
    set.elements()
        .search(|probe: T::Ref<'_>| element.cmp_element(probe).reverse())
}

/// Gets the encoded `set` with the `element` added.
///
/// Gets `None` if the `element` is in the set.
///
/// # Note
/// - The `set` of the elements `T` is a field of a value that nothing holds.
/// - The `element` is added in the order of the elements.
///
/// # Errors
/// - The `element` can't be encoded or needs too many levels.
/// - The set would be too large.
///
/// # Safety
/// The `set` must be valid.
pub unsafe fn set_with_element_unchecked<T>(
    set: &[u8],
    element: &T,
) -> Result<Option<Vec<u8>>, Error>
where
    T: Element,
{
    check_value(element)?;
    let set: SetRef<'_, T> = unsafe { SetRef::new_unchecked(set) };
    let Err(index) = find_element(set, element) else {
        return Ok(None);
    };
    let elements: ListRef<'_, T> = set.elements();
    encode_list::<T, T, _>(elements.len() + 1, |new: usize| match new.cmp(&index) {
        Ordering::Less => Edited::encoded(unsafe { elements.element_bytes_unchecked(new) }),
        Ordering::Equal => Edited::Value(element),
        Ordering::Greater => Edited::encoded(unsafe { elements.element_bytes_unchecked(new - 1) }),
    })
    .map(Some)
}

/// Gets the encoded `set` without the `element`.
///
/// Gets `None` if the `element` isn't in the set.
///
/// # Note
/// - The `set` of the elements `T` is a field of a value that nothing holds.
///
/// # Errors
/// Returns an error if the set can't be encoded again.
///
/// # Safety
/// The `set` must be valid.
pub unsafe fn set_without_element_unchecked<T>(
    set: &[u8],
    element: &T,
) -> Result<Option<Vec<u8>>, Error>
where
    T: Element,
{
    let set: SetRef<'_, T> = unsafe { SetRef::new_unchecked(set) };
    let Ok(index) = find_element(set, element) else {
        return Ok(None);
    };
    let elements: ListRef<'_, T> = set.elements();
    encode_list::<T, T, _>(elements.len() - 1, |new: usize| {
        let old: usize = if new < index { new } else { new + 1 };
        Edited::encoded(unsafe { elements.element_bytes_unchecked(old) })
    })
    .map(Some)
}
