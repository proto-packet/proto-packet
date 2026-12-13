use crate::Error;
use crate::io::MAX_NESTED_LEVELS;
use crate::io::{Element, ListRef, ListView, Source};
use crate::support::{
    cmp_packed_bytes, cmp_sequences, cmp_variable_bytes, cmp_written_bytes, elements_len_nested,
    encode_slice_unchecked,
};
use std::cmp::Ordering;

/// A list is written from a slice of the sources of its elements.
unsafe impl<S> Source for [S]
where
    S: Source,
{
    type Native = Vec<S::Native>;

    #[inline]
    fn source_len(&self) -> Result<usize, Error> {
        elements_len_nested::<S, _>(self.iter(), MAX_NESTED_LEVELS)
    }

    #[inline]
    fn source_len_nested(&self, levels: usize) -> Result<usize, Error> {
        elements_len_nested::<S, _>(self.iter(), levels)
    }

    #[inline]
    unsafe fn encode_source_unchecked(&self, target: &mut [u8]) -> usize {
        unsafe { encode_slice_unchecked(self, target, 0) }
    }
}

/// A list is written from a vec of the sources of its elements.
unsafe impl<S> Source for Vec<S>
where
    S: Source,
{
    type Native = Vec<S::Native>;

    #[inline]
    fn source_len(&self) -> Result<usize, Error> {
        self.as_slice().source_len()
    }

    #[inline]
    fn source_len_nested(&self, levels: usize) -> Result<usize, Error> {
        self.as_slice().source_len_nested(levels)
    }

    #[inline]
    unsafe fn encode_source_unchecked(&self, target: &mut [u8]) -> usize {
        unsafe { self.as_slice().encode_source_unchecked(target) }
    }
}

unsafe impl<T> Element for Vec<T>
where
    T: Element,
{
    type Ref<'a> = ListRef<'a, T>;

    type View<'a> = ListView<'a, T>;

    const SIZE: Option<usize> = None;

    const LEVELS: Option<usize> = T::LEVELS;

    fn validate_element(bytes: &[u8]) -> Result<(), Error> {
        ListRef::<T>::validate(bytes)
    }

    fn validate_nested_element(bytes: &[u8], levels: usize) -> Result<(), Error> {
        ListRef::<T>::validate_nested(bytes, levels)
    }

    unsafe fn read_element_unchecked(bytes: &[u8]) -> Self::Ref<'_> {
        unsafe { ListRef::new_unchecked(bytes) }
    }

    fn decode_element(element: Self::Ref<'_>) -> Self {
        element.decode()
    }

    fn element_view(&self) -> Self::View<'_> {
        ListView::Native(self.as_slice())
    }

    fn ref_view(element: Self::Ref<'_>) -> Self::View<'_> {
        ListView::Encoded(element)
    }

    fn eq_element(&self, element: Self::Ref<'_>) -> bool {
        ListView::Native(self.as_slice()) == ListView::Encoded(element)
    }

    fn cmp_element(&self, element: Self::Ref<'_>) -> Ordering {
        cmp_sequences(self.iter(), element.iter(), |a: &T, b: T::Ref<'_>| {
            a.cmp_element(b)
        })
    }

    fn cmp_refs(a: Self::Ref<'_>, b: Self::Ref<'_>) -> Ordering {
        cmp_sequences(a.iter(), b.iter(), T::cmp_refs)
    }

    fn cmp_element_bytes(&self, other: &Self) -> Ordering {
        let order: Option<Ordering> = match T::SIZE {
            Some(_) if T::IS_BIT => None,
            Some(size) if size > 0 => {
                match (self.len().checked_mul(size), other.len().checked_mul(size)) {
                    (Some(_), Some(_)) => Some(cmp_packed_bytes(self, other)),
                    (Some(_), None) => Some(Ordering::Less),
                    (None, Some(_)) => Some(Ordering::Greater),
                    (None, None) => None,
                }
            }
            _ => cmp_variable_bytes(self, other, true),
        };
        order.unwrap_or_else(|| cmp_written_bytes(self, other))
    }
}
