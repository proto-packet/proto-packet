use crate::Error;
use crate::io::{Element, ListRef, ListView, Source};
use crate::support::{
    cmp_packed_bytes, cmp_variable_bytes, cmp_written_bytes, encode_list_unchecked, list_len,
    list_len_nested,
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
        list_len(self)
    }

    #[inline]
    fn source_len_nested(&self, levels: usize) -> Result<usize, Error> {
        list_len_nested(self, levels)
    }

    #[inline]
    unsafe fn encode_source_unchecked(&self, target: &mut [u8]) -> usize {
        unsafe { encode_list_unchecked(self, target, 0) }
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

/// Compares the `list` to the read `element`, by their elements.
///
/// # Note
/// - A list comes after the lists it extends.
fn cmp_list_to_ref<T>(list: &[T], element: ListRef<'_, T>) -> Ordering
where
    T: Element,
{
    for (a, b) in list.iter().zip(element.iter()) {
        let order: Ordering = a.cmp_element(b);
        if order != Ordering::Equal {
            return order;
        }
    }
    list.len().cmp(&element.len())
}

/// Compares two read lists, by their elements. A list comes after the lists it extends.
fn cmp_list_refs<T>(a: ListRef<'_, T>, b: ListRef<'_, T>) -> Ordering
where
    T: Element,
{
    for (a, b) in a.iter().zip(b.iter()) {
        let order: Ordering = T::cmp_refs(a, b);
        if order != Ordering::Equal {
            return order;
        }
    }
    a.len().cmp(&b.len())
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
        cmp_list_to_ref(self.as_slice(), element)
    }

    fn cmp_refs(a: Self::Ref<'_>, b: Self::Ref<'_>) -> Ordering {
        cmp_list_refs(a, b)
    }

    fn cmp_bytes(&self, other: &Self) -> Ordering {
        let order: Option<Ordering> = match T::SIZE {
            Some(size) if size > 0 => Some(cmp_packed_bytes(self, other)),
            _ => cmp_variable_bytes(self, other, true),
        };
        order.unwrap_or_else(|| cmp_written_bytes(self, other))
    }
}
