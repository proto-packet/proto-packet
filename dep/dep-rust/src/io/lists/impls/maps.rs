use crate::Error;
use crate::io::MAX_NESTED_LEVELS;
use crate::io::{Element, ListRef, MapRef, MapView, Source};
use crate::support::{
    cmp_sequences, encode_entries_unchecked, entries_len_nested, is_within_levels, most_levels,
};
use alloc::collections::BTreeMap;
use core::cmp::Ordering;

/// A map is written from a map of the sources of its keys and its values.
///
/// # Note
/// - The order of a source key must be the order of its native type.
unsafe impl<K, V> Source for BTreeMap<K, V>
where
    K: Source + Ord,
    V: Source,
{
    type Native = BTreeMap<K::Native, V::Native>;

    #[inline]
    fn source_len(&self) -> Result<usize, Error> {
        self.source_len_nested(MAX_NESTED_LEVELS)
    }

    #[inline]
    fn source_len_nested(&self, levels: usize) -> Result<usize, Error> {
        entries_len_nested::<K, V, _, _>(self.keys(), self.values(), levels)
    }

    #[inline]
    unsafe fn encode_source_unchecked(&self, target: &mut [u8]) -> usize {
        unsafe { encode_entries_unchecked::<K, V, _, _>(self.keys(), self.values(), target, 0) }
    }
}

/// A map is written from an encoded map ref without decoding its entries.
unsafe impl<K, V> Source for MapRef<'_, K, V>
where
    K: Element,
    V: Element,
{
    type Native = BTreeMap<K, V>;

    #[inline]
    fn source_len(&self) -> Result<usize, Error> {
        Ok(self.as_bytes().len())
    }

    #[inline]
    fn source_len_nested(&self, levels: usize) -> Result<usize, Error> {
        if !self.is_empty() {
            if !is_within_levels(levels, K::LEVELS) {
                ListRef::<K>::validate_nested(self.keys().as_bytes(), levels)?;
            }
            if !is_within_levels(levels, V::LEVELS) {
                self.value_elements().validate_nested(levels)?;
            }
        }
        Ok(self.as_bytes().len())
    }

    #[inline]
    fn source_bytes(&self) -> Option<&[u8]> {
        Some(self.as_bytes())
    }

    #[inline]
    unsafe fn encode_source_unchecked(&self, target: &mut [u8]) -> usize {
        let bytes: &[u8] = self.as_bytes();
        unsafe { target.get_unchecked_mut(..bytes.len()) }.copy_from_slice(bytes);
        bytes.len()
    }
}

/// A map is written from a map view.
unsafe impl<K, V> Source for MapView<'_, K, V>
where
    K: Element,
    V: Element,
{
    type Native = BTreeMap<K, V>;

    #[inline]
    fn source_len(&self) -> Result<usize, Error> {
        match self {
            Self::Native(entries) => entries.source_len(),
            Self::Encoded(entries) => entries.source_len(),
        }
    }

    #[inline]
    fn source_len_nested(&self, levels: usize) -> Result<usize, Error> {
        match self {
            Self::Native(entries) => entries.source_len_nested(levels),
            Self::Encoded(entries) => entries.source_len_nested(levels),
        }
    }

    #[inline]
    fn source_bytes(&self) -> Option<&[u8]> {
        match self {
            Self::Native(_) => None,
            Self::Encoded(entries) => entries.source_bytes(),
        }
    }

    #[inline]
    unsafe fn encode_source_unchecked(&self, target: &mut [u8]) -> usize {
        match self {
            Self::Native(entries) => unsafe { entries.encode_source_unchecked(target) },
            Self::Encoded(entries) => unsafe { entries.encode_source_unchecked(target) },
        }
    }
}

unsafe impl<K, V> Element for BTreeMap<K, V>
where
    K: Element,
    V: Element,
{
    type Ref<'a> = MapRef<'a, K, V>;

    type View<'a> = MapView<'a, K, V>;

    const SIZE: Option<usize> = None;

    const LEVELS: Option<usize> = most_levels(K::LEVELS, V::LEVELS);

    fn validate_element(bytes: &[u8]) -> Result<(), Error> {
        MapRef::<K, V>::validate(bytes)
    }

    fn validate_nested_element(bytes: &[u8], levels: usize) -> Result<(), Error> {
        MapRef::<K, V>::validate_nested(bytes, levels)
    }

    unsafe fn read_element_unchecked(bytes: &[u8]) -> Self::Ref<'_> {
        unsafe { MapRef::new_unchecked(bytes) }
    }

    fn decode_element(element: Self::Ref<'_>) -> Self {
        element.decode()
    }

    fn element_view(&self) -> Self::View<'_> {
        MapView::Native(self)
    }

    fn ref_view(element: Self::Ref<'_>) -> Self::View<'_> {
        MapView::Encoded(element)
    }

    fn eq_element(&self, element: Self::Ref<'_>) -> bool {
        MapView::Native(self) == MapView::Encoded(element)
    }

    fn cmp_element(&self, element: Self::Ref<'_>) -> Ordering {
        cmp_sequences(
            self.iter(),
            element.iter(),
            |(key, value): (&K, &V), (key_ref, value_ref): (K::Ref<'_>, V::Ref<'_>)| {
                key.cmp_element(key_ref)
                    .then_with(|| value.cmp_element(value_ref))
            },
        )
    }

    fn cmp_refs(a: Self::Ref<'_>, b: Self::Ref<'_>) -> Ordering {
        cmp_sequences(
            a.iter(),
            b.iter(),
            |(a_key, a_value): (K::Ref<'_>, V::Ref<'_>), (b_key, b_value)| {
                K::cmp_refs(a_key, b_key).then_with(|| V::cmp_refs(a_value, b_value))
            },
        )
    }
}
