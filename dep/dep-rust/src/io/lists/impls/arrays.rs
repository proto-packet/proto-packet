use crate::Error;
use crate::io::{ArrayRef, ArrayView, Element, Source};
use crate::support::{
    array_len, array_len_nested, cmp_packed_bytes, cmp_variable_bytes, cmp_written_bytes,
    encode_tail_array_unchecked,
};
use std::cmp::Ordering;

/// An array is written from an array of the sources of its elements.
unsafe impl<S, const N: usize> Source for [S; N]
where
    S: Source,
{
    type Native = [S::Native; N];

    #[inline]
    fn source_len(&self) -> Result<usize, Error> {
        array_len(Some(self))
    }

    #[inline]
    fn source_len_nested(&self, levels: usize) -> Result<usize, Error> {
        array_len_nested(Some(self), levels)
    }

    #[inline]
    unsafe fn encode_source_unchecked(&self, target: &mut [u8]) -> usize {
        unsafe { encode_tail_array_unchecked(Some(self), target, 0) }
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
        for (a, b) in self.iter().zip(element.iter()) {
            let order: Ordering = a.cmp_element(b);
            if order != Ordering::Equal {
                return order;
            }
        }
        Ordering::Equal
    }

    fn cmp_refs(a: Self::Ref<'_>, b: Self::Ref<'_>) -> Ordering {
        for (a, b) in a.iter().zip(b.iter()) {
            let order: Ordering = T::cmp_refs(a, b);
            if order != Ordering::Equal {
                return order;
            }
        }
        Ordering::Equal
    }

    fn cmp_bytes(&self, other: &Self) -> Ordering {
        // an array of bits is written to compare, & an array of elements of no size is no bytes
        let order: Option<Ordering> = match T::SIZE {
            _ if T::IS_BIT => None,
            Some(0) => Some(Ordering::Equal),
            Some(_) => Some(cmp_packed_bytes(self, other)),
            None => cmp_variable_bytes(self, other, false),
        };
        order.unwrap_or_else(|| cmp_written_bytes(self, other))
    }
}
