use crate::Error;
use crate::io::{Element, EncodedEndList, Source};
use crate::support::{check_exact_len, check_utf8, encode_string_unchecked};
use alloc::string::{String, ToString};
use core::cmp::Ordering;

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

    #[inline]
    fn validate_element(bytes: &[u8]) -> Result<(), Error> {
        check_utf8(bytes)
    }

    #[inline]
    fn validate_ended_elements(bytes: &[u8], count: usize) -> Result<(), Error> {
        validate_text_run(bytes, count)
    }

    #[inline]
    unsafe fn read_element_unchecked(bytes: &[u8]) -> Self::Ref<'_> {
        unsafe { core::str::from_utf8_unchecked(bytes) }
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
    fn cmp_element_bytes(&self, other: &Self) -> Ordering {
        self.as_bytes().cmp(other.as_bytes())
    }
}

/// Validates the `count` strings of the `bytes` that follow their end list, as one run of text.
///
/// # Note
/// - The run is UTF-8, so each string is UTF-8 when each end is the start of a character.
/// - The start of a character isn't a continuation byte of the form `10xxxxxx`.
/// - No strings are no bytes. Any other count starts with its end list.
#[inline]
fn validate_text_run(bytes: &[u8], count: usize) -> Result<(), Error> {
    if count == 0 {
        return check_exact_len(bytes, 0);
    }
    let ends: EncodedEndList<'_> = EncodedEndList::new(bytes, count)?;
    let len: usize = bytes.len();
    let start: usize = unsafe { ends.range_unchecked(0, len) }.start;
    check_utf8(unsafe { bytes.get_unchecked(start..) })?;
    let is_split = |end: usize| {
        bytes
            .get(end)
            .is_some_and(|byte: &u8| *byte & 0b1100_0000 == 0b1000_0000)
    };
    if (0..count - 1).any(|index: usize| is_split(unsafe { ends.end_unchecked(index, len) })) {
        Err(Error::InvalidUtf8)
    } else {
        Ok(())
    }
}
