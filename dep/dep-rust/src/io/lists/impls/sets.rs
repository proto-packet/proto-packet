use crate::Error;
use crate::build::Set;
use crate::io::{Element, SetRef, SetView, Source};
use std::cmp::Ordering;
use std::collections::BTreeSet;

/// A set is written from a set of the sources of its elements.
///
/// # Note
/// - The order of a source element must be the order of its native type.
unsafe impl<S> Source for BTreeSet<S>
where
    S: Source + Ord,
{
    type Native = BTreeSet<S::Native>;

    #[inline]
    fn source_len(&self) -> Result<usize, Error> {
        Set::from(self).encoded_len()
    }

    #[inline]
    fn source_len_nested(&self, levels: usize) -> Result<usize, Error> {
        Set::from(self).encoded_len_nested(levels)
    }

    #[inline]
    unsafe fn encode_source_unchecked(&self, target: &mut [u8]) -> usize {
        unsafe { Set::from(self).encode_unchecked(target, 0) }
    }
}

unsafe impl<T> Element for BTreeSet<T>
where
    T: Element,
{
    type Ref<'a> = SetRef<'a, T>;

    type View<'a> = SetView<'a, T>;

    const SIZE: Option<usize> = None;

    const LEVELS: Option<usize> = T::LEVELS;

    fn validate_element(bytes: &[u8]) -> Result<(), Error> {
        SetRef::<T>::validate(bytes)
    }

    fn validate_nested_element(bytes: &[u8], levels: usize) -> Result<(), Error> {
        SetRef::<T>::validate_nested(bytes, levels)
    }

    unsafe fn read_element_unchecked(bytes: &[u8]) -> Self::Ref<'_> {
        unsafe { SetRef::new_unchecked(bytes) }
    }

    fn decode_element(element: Self::Ref<'_>) -> Self {
        element.decode()
    }

    fn element_view(&self) -> Self::View<'_> {
        SetView::Native(self)
    }

    fn ref_view(element: Self::Ref<'_>) -> Self::View<'_> {
        SetView::Encoded(element)
    }

    fn eq_element(&self, element: Self::Ref<'_>) -> bool {
        SetView::Native(self) == SetView::Encoded(element)
    }

    fn cmp_element(&self, element: Self::Ref<'_>) -> Ordering {
        for (a, b) in self.iter().zip(element.iter()) {
            let order: Ordering = a.cmp_element(b);
            if order != Ordering::Equal {
                return order;
            }
        }
        self.len().cmp(&element.len())
    }

    fn cmp_refs(a: Self::Ref<'_>, b: Self::Ref<'_>) -> Ordering {
        <Vec<T> as Element>::cmp_refs(a.elements(), b.elements())
    }
}
