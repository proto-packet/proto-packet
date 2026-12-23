use crate::Error;
use crate::io::{ArrayRef, ArrayView, Element, MAX_NESTED_LEVELS, Source};
use crate::support::{
    array_elements_len_nested, cmp_packed_bytes, cmp_sequences, cmp_variable_bytes,
    cmp_written_bytes, encode_array_elements_unchecked, is_within_levels,
};
use alloc::boxed::Box;
use core::cmp::Ordering;

/// An array is written from an array of the sources of its elements.
unsafe impl<S, const N: usize> Source for [S; N]
where
    S: Source,
{
    type Native = [S::Native; N];

    #[inline]
    fn source_len(&self) -> Result<usize, Error> {
        array_elements_len_nested::<S, _>(self.iter(), MAX_NESTED_LEVELS)
    }

    #[inline]
    fn source_len_nested(&self, levels: usize) -> Result<usize, Error> {
        array_elements_len_nested::<S, _>(self.iter(), levels)
    }

    #[inline]
    unsafe fn encode_source_unchecked(&self, target: &mut [u8]) -> usize {
        unsafe { encode_array_elements_unchecked::<S, _>(self.iter(), target, 0) }
    }
}

/// An array is written from an encoded array ref without decoding its elements.
unsafe impl<T, const N: usize> Source for ArrayRef<'_, T, N>
where
    T: Element,
{
    type Native = [T; N];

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

/// An array is written from an array view.
unsafe impl<T, const N: usize> Source for ArrayView<'_, T, N>
where
    T: Element,
{
    type Native = [T; N];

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

unsafe impl<T, const N: usize> Element for [T; N]
where
    T: Element,
{
    type Ref<'a> = ArrayRef<'a, T, N>;

    type View<'a> = ArrayView<'a, T, N>;

    const SIZE: Option<usize> = ArrayRef::<T, N>::SIZE;

    const LEVELS: Option<usize> = T::LEVELS;

    fn validate_element(bytes: &[u8]) -> Result<(), Error> {
        ArrayRef::<T, N>::validate(bytes)
    }

    fn validate_nested_element(bytes: &[u8], levels: usize) -> Result<(), Error> {
        ArrayRef::<T, N>::validate_nested(bytes, levels)
    }

    unsafe fn read_element_unchecked(bytes: &[u8]) -> Self::Ref<'_> {
        unsafe { ArrayRef::new_unchecked(bytes) }
    }

    fn decode_element(element: Self::Ref<'_>) -> Self {
        element.decode()
    }

    fn decode_element_boxed(element: Self::Ref<'_>) -> Box<Self> {
        element.decode_boxed()
    }

    fn element_view(&self) -> Self::View<'_> {
        ArrayView::Native(self)
    }

    fn ref_view(element: Self::Ref<'_>) -> Self::View<'_> {
        ArrayView::Encoded(element)
    }

    fn eq_element(&self, element: Self::Ref<'_>) -> bool {
        ArrayView::Native(self) == ArrayView::Encoded(element)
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
        // an array of bits is written to compare, and an array of elements of no size is no bytes
        let order: Option<Ordering> = match T::SIZE {
            _ if T::IS_BIT => None,
            Some(0) => Some(Ordering::Equal),
            Some(_) => Some(cmp_packed_bytes(self, other)),
            None => cmp_variable_bytes(self, other, false),
        };
        order.unwrap_or_else(|| cmp_written_bytes(self, other))
    }
}
