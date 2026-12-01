use crate::Error;
use crate::io::{Element, Source};
use crate::support::{check_utf8, encode_string_unchecked};
use std::cmp::Ordering;

/// A `string` is written from its text.
unsafe impl Source for String {
    type Native = Self;

    #[inline]
    fn source_len(&self) -> Result<usize, Error> {
        self.as_str().source_len()
    }

    #[inline]
    fn source_bytes(&self) -> Option<&[u8]> {
        Some(self.as_bytes())
    }

    #[inline]
    unsafe fn encode_source_unchecked(&self, target: &mut [u8]) -> usize {
        unsafe { self.as_str().encode_source_unchecked(target) }
    }
}

/// A `string` is written from borrowed text too.
unsafe impl Source for str {
    type Native = String;

    #[inline]
    fn source_len(&self) -> Result<usize, Error> {
        Ok(self.len())
    }

    #[inline]
    fn source_bytes(&self) -> Option<&[u8]> {
        Some(self.as_bytes())
    }

    #[inline]
    unsafe fn encode_source_unchecked(&self, target: &mut [u8]) -> usize {
        unsafe { encode_string_unchecked(self, target, 0) }
    }
}

unsafe impl Element for String {
    type Ref<'a> = &'a str;

    type View<'a> = &'a str;

    const SIZE: Option<usize> = None;

    const LEVELS: Option<usize> = Some(0);

    const IS_TEXT: bool = true;

    #[inline]
    fn validate_element(bytes: &[u8]) -> Result<(), Error> {
        check_utf8(bytes)
    }

    #[inline]
    unsafe fn read_element_unchecked(bytes: &[u8]) -> Self::Ref<'_> {
        unsafe { std::str::from_utf8_unchecked(bytes) }
    }

    #[inline]
    fn decode_element(element: Self::Ref<'_>) -> Self {
        element.to_string()
    }

    #[inline]
    fn element_view(&self) -> Self::View<'_> {
        self.as_str()
    }

    #[inline]
    fn ref_view(element: Self::Ref<'_>) -> Self::View<'_> {
        element
    }

    #[inline]
    fn eq_element(&self, element: Self::Ref<'_>) -> bool {
        self == element
    }

    #[inline]
    fn cmp_element(&self, element: Self::Ref<'_>) -> Ordering {
        self.as_str().cmp(element)
    }

    #[inline]
    fn cmp_refs(a: Self::Ref<'_>, b: Self::Ref<'_>) -> Ordering {
        a.cmp(b)
    }

    #[inline]
    fn cmp_bytes(&self, other: &Self) -> Ordering {
        self.as_bytes().cmp(other.as_bytes())
    }
}
