use crate::Error;
use crate::io::{Element, Source};
use crate::support::encode_u8_unchecked;
use core::cmp::Ordering;

/// An optional element is its presence byte and then its value.
///
/// # Note
/// - The value of an absent element is zeros, or no bytes.
/// - The presence byte is 1 when the element is present.
/// - A type that is never all zeros has no presence byte. (see [Element::IS_NEVER_ZERO])
/// - An element without a presence byte is absent when its value is zeros or no bytes.
/// - An absent element sorts first, and its bytes do too.
unsafe impl<S> Source for Option<S>
where
    S: Source,
{
    type Native = Option<S::Native>;

    #[inline]
    fn source_len(&self) -> Result<usize, Error> {
        let value: usize = match self {
            Some(value) => value.source_len()?,
            None => S::Native::SIZE.unwrap_or(0),
        };
        value
            .checked_add(presence_size::<S::Native>())
            .ok_or(Error::TooLarge)
    }

    #[inline]
    fn source_len_nested(&self, levels: usize) -> Result<usize, Error> {
        let value: usize = match self {
            Some(value) => value.source_len_nested(levels)?,
            None => S::Native::SIZE.unwrap_or(0),
        };
        value
            .checked_add(presence_size::<S::Native>())
            .ok_or(Error::TooLarge)
    }

    #[inline]
    unsafe fn encode_source_unchecked(&self, target: &mut [u8]) -> usize {
        let offset: usize = presence_size::<S::Native>();
        if offset == 1 {
            unsafe { encode_u8_unchecked(u8::from(self.is_some()), target, 0) };
        }
        let value: &mut [u8] = unsafe { target.get_unchecked_mut(offset..) };
        let len: usize = match self {
            Some(present) => unsafe { present.encode_source_unchecked(value) },
            None => {
                let size: usize = S::Native::SIZE.unwrap_or(0);
                unsafe { value.get_unchecked_mut(..size) }.fill(0);
                size
            }
        };
        offset + len
    }
}

unsafe impl<T> Element for Option<T>
where
    T: Element,
{
    type Ref<'a> = Option<T::Ref<'a>>;

    type View<'a> = Option<T::View<'a>>;

    const SIZE: Option<usize> = match T::SIZE {
        Some(size) if T::IS_NEVER_ZERO => Some(size),
        Some(size) => match size.checked_add(1) {
            Some(size) => Some(size),
            None => panic!("optional element size overflows usize"),
        },
        None => None,
    };

    const LEVELS: Option<usize> = T::LEVELS;

    const IS_ORDERED_BY_BYTES: bool = T::IS_ORDERED_BY_BYTES;

    #[inline]
    fn validate_element(bytes: &[u8]) -> Result<(), Error> {
        match optional_value::<T>(bytes)? {
            Some(value) => T::validate_element(value),
            None => Ok(()),
        }
    }

    #[inline]
    fn validate_nested_element(bytes: &[u8], levels: usize) -> Result<(), Error> {
        match optional_value::<T>(bytes)? {
            Some(value) => T::validate_nested_element(value, levels),
            None => Ok(()),
        }
    }

    #[inline]
    unsafe fn read_element_unchecked(bytes: &[u8]) -> Self::Ref<'_> {
        if T::IS_NEVER_ZERO {
            if bytes.iter().all(|byte: &u8| *byte == 0) {
                None
            } else {
                Some(unsafe { T::read_element_unchecked(bytes) })
            }
        } else if unsafe { *bytes.get_unchecked(0) } == PRESENT {
            Some(unsafe { T::read_element_unchecked(bytes.get_unchecked(1..)) })
        } else {
            None
        }
    }

    #[inline]
    fn decode_element(element: Self::Ref<'_>) -> Self {
        element.map(T::decode_element)
    }

    #[inline]
    fn element_view(&self) -> Self::View<'_> {
        self.as_ref().map(T::element_view)
    }

    #[inline]
    fn ref_view(element: Self::Ref<'_>) -> Self::View<'_> {
        element.map(T::ref_view)
    }

    #[inline]
    fn eq_element(&self, element: Self::Ref<'_>) -> bool {
        match (self, element) {
            (Some(value), Some(element)) => value.eq_element(element),
            (None, None) => true,
            (Some(_), None) | (None, Some(_)) => false,
        }
    }

    #[inline]
    fn cmp_element(&self, element: Self::Ref<'_>) -> Ordering {
        match (self, element) {
            (Some(value), Some(element)) => value.cmp_element(element),
            (None, None) => Ordering::Equal,
            (None, Some(_)) => Ordering::Less,
            (Some(_), None) => Ordering::Greater,
        }
    }

    #[inline]
    fn cmp_refs(a: Self::Ref<'_>, b: Self::Ref<'_>) -> Ordering {
        match (a, b) {
            (Some(a), Some(b)) => T::cmp_refs(a, b),
            (None, None) => Ordering::Equal,
            (None, Some(_)) => Ordering::Less,
            (Some(_), None) => Ordering::Greater,
        }
    }

    #[inline]
    fn cmp_element_bytes(&self, other: &Self) -> Ordering {
        // an absent value is a `0` byte, zeros or no bytes, which are before any present value
        match (self, other) {
            (Some(a), Some(b)) => a.cmp_element_bytes(b),
            (None, None) => Ordering::Equal,
            (None, Some(_)) => Ordering::Less,
            (Some(_), None) => Ordering::Greater,
        }
    }
}

/// The presence byte of a present optional element.
const PRESENT: u8 = 1;

/// The presence byte of an absent optional element.
const ABSENT: u8 = 0;

/// Gets the size of the presence byte of an optional element of the type `T`, or 0 without one.
#[inline]
const fn presence_size<T>() -> usize
where
    T: Element,
{
    if T::IS_NEVER_ZERO { 0 } else { 1 }
}

/// Gets the bytes of the value of the optional element of the type `T` in the `bytes`.
///
/// Returns `None` if the element is absent.
///
/// # Errors
/// - The presence byte is not 0 or 1.
/// - An absent element is not zeros or not empty.
#[inline]
fn optional_value<T>(bytes: &[u8]) -> Result<Option<&[u8]>, Error>
where
    T: Element,
{
    let absent_len: usize = T::SIZE.unwrap_or(0);
    let is_zeros = |value: &[u8]| -> bool {
        value.len() == absent_len && value.iter().all(|byte: &u8| *byte == 0)
    };
    if T::IS_NEVER_ZERO {
        return Ok(if is_zeros(bytes) { None } else { Some(bytes) });
    }
    match bytes.split_first() {
        Some((&PRESENT, value)) => Ok(Some(value)),
        Some((&ABSENT, value)) if is_zeros(value) => Ok(None),
        _ => Err(Error::InvalidOptional),
    }
}
