use crate::Error;
use crate::io::{BitsetRef, Element, Source};
use crate::types::Bitset;
use std::cmp::Ordering;

unsafe impl Source for Bitset {
    type Native = Self;

    #[inline]
    fn source_len(&self) -> Result<usize, Error> {
        Ok(self.as_encoded().encoded_len())
    }

    #[inline]
    unsafe fn encode_source_unchecked(&self, target: &mut [u8]) -> usize {
        unsafe { self.as_encoded().encode_unchecked(target) }
    }
}

/// A bitset is the count of unused bits in its last byte, then its bits. (see [BitsetRef])
unsafe impl Element for Bitset {
    type Ref<'a> = BitsetRef<'a>;

    type View<'a> = BitsetRef<'a>;

    const SIZE: Option<usize> = None;

    const LEVELS: Option<usize> = Some(0);

    #[inline]
    fn validate_element(bytes: &[u8]) -> Result<(), Error> {
        BitsetRef::validate(bytes)
    }

    #[inline]
    unsafe fn read_element_unchecked(bytes: &[u8]) -> Self::Ref<'_> {
        unsafe { BitsetRef::new_unchecked(bytes) }
    }

    #[inline]
    fn decode_element(element: Self::Ref<'_>) -> Self {
        element.decode()
    }

    #[inline]
    fn element_view(&self) -> Self::View<'_> {
        self.as_encoded()
    }

    #[inline]
    fn ref_view(element: Self::Ref<'_>) -> Self::View<'_> {
        element
    }

    #[inline]
    fn eq_element(&self, element: Self::Ref<'_>) -> bool {
        self.as_encoded() == element
    }

    #[inline]
    fn cmp_element(&self, element: Self::Ref<'_>) -> Ordering {
        self.as_encoded().cmp(&element)
    }

    #[inline]
    fn cmp_refs(a: Self::Ref<'_>, b: Self::Ref<'_>) -> Ordering {
        a.cmp(&b)
    }
}
