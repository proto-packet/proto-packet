use crate::Error;
use crate::io::MAX_NESTED_LEVELS;
use crate::io::{Element, ListRef, ListView, Source};
use crate::support::{
    cmp_packed_bytes, cmp_sequences, cmp_variable_bytes, cmp_written_bytes, elements_len_nested,
    encode_slice_unchecked, is_within_levels,
};
use alloc::vec::Vec;
use core::cmp::Ordering;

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

/// A list is written from an encoded list ref without decoding its elements.
unsafe impl<T> Source for ListRef<'_, T>
where
    T: Element,
{
    type Native = Vec<T>;

    #[inline]
    fn source_len(&self) -> Result<usize, Error> {
        Ok(self.as_bytes().len())
    }

    #[inline]
    fn source_len_nested(&self, levels: usize) -> Result<usize, Error> {
        if !is_within_levels(levels, T::LEVELS) {
            Self::validate_nested(self.as_bytes(), levels)?;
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

/// A list is written from a list view.
unsafe impl<T> Source for ListView<'_, T>
where
    T: Element,
{
    type Native = Vec<T>;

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
