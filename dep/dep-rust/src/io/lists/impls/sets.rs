use crate::Error;
use crate::io::{Element, ListRef, MAX_NESTED_LEVELS, SetRef, SetView, Source};
use crate::support::{
    cmp_sequences, elements_len_nested, encode_sources_unchecked, is_within_levels,
};
use alloc::collections::BTreeSet;
use alloc::vec::Vec;
use core::cmp::Ordering;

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
        self.source_len_nested(MAX_NESTED_LEVELS)
    }

    #[inline]
    fn source_len_nested(&self, levels: usize) -> Result<usize, Error> {
        elements_len_nested::<S, _>(self.iter(), levels)
    }

    #[inline]
    unsafe fn encode_source_unchecked(&self, target: &mut [u8]) -> usize {
        unsafe { encode_sources_unchecked::<S, _>(self.iter(), target, 0) }
    }
}

/// A set is written from an encoded set ref without decoding its elements.
unsafe impl<T> Source for SetRef<'_, T>
where
    T: Element,
{
    type Native = BTreeSet<T>;

    #[inline]
    fn source_len(&self) -> Result<usize, Error> {
        Ok(self.as_bytes().len())
    }

    #[inline]
    fn source_len_nested(&self, levels: usize) -> Result<usize, Error> {
        if !is_within_levels(levels, T::LEVELS) {
            ListRef::<T>::validate_nested(self.as_bytes(), levels)?;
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

/// A set is written from a set view.
unsafe impl<T> Source for SetView<'_, T>
where
    T: Element,
{
    type Native = BTreeSet<T>;

    #[inline]
    fn source_len(&self) -> Result<usize, Error> {
        match self {
            Self::Native(elements) => elements.source_len(),
            Self::Encoded(elements) => elements.source_len(),
        }
    }

    #[inline]
    fn source_len_nested(&self, levels: usize) -> Result<usize, Error> {
        match self {
            Self::Native(elements) => elements.source_len_nested(levels),
            Self::Encoded(elements) => elements.source_len_nested(levels),
        }
    }

    #[inline]
    fn source_bytes(&self) -> Option<&[u8]> {
        match self {
            Self::Native(_) => None,
            Self::Encoded(elements) => elements.source_bytes(),
        }
    }

    #[inline]
    unsafe fn encode_source_unchecked(&self, target: &mut [u8]) -> usize {
        match self {
            Self::Native(elements) => unsafe { elements.encode_source_unchecked(target) },
            Self::Encoded(elements) => unsafe { elements.encode_source_unchecked(target) },
        }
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
        cmp_sequences(self.iter(), element.iter(), |a: &T, b: T::Ref<'_>| {
            a.cmp_element(b)
        })
    }

    fn cmp_refs(a: Self::Ref<'_>, b: Self::Ref<'_>) -> Ordering {
        <Vec<T> as Element>::cmp_refs(a.elements(), b.elements())
    }
}
