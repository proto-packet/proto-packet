use crate::Error;
use crate::io::MAX_NESTED_LEVELS;
use crate::io::{Element, MapRef, MapView, Source};
use crate::support::{cmp_sequences, encode_entries_unchecked, entries_len_nested, most_levels};
use std::cmp::Ordering;
use std::collections::BTreeMap;

/// A map is written from a map of the sources of its keys & its values.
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
