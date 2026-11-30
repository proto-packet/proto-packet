use crate::DecodeError;
use crate::build::Source;
use crate::io::Element;
use crate::io::{
    array_len, array_len_nested, encode_map_unchecked, encode_tail_array_unchecked, map_len,
    map_len_nested, most_levels,
};
use crate::types::Bitset;
use std::collections::BTreeMap;

impl<T> Source for T
where
    T: Element,
{
    const SIZE: Option<usize> = <T as Element>::SIZE;

    const LEVELS: Option<usize> = <T as Element>::LEVELS;

    const IS_BIT: bool = <T as Element>::IS_BIT;

    const IS_NEVER_ZERO: bool = <T as Element>::IS_NEVER_ZERO;

    #[inline]
    fn source_len(&self) -> Result<usize, DecodeError> {
        self.element_len()
    }

    #[inline]
    fn source_len_nested(&self, levels: usize) -> Result<usize, DecodeError> {
        self.element_len_nested(levels)
    }

    #[inline]
    unsafe fn encode_source_unchecked(&self, target: &mut [u8]) -> usize {
        unsafe { self.encode_element_unchecked(target) }
    }

    #[inline]
    unsafe fn encode_sources_unchecked(sources: &[Self], target: &mut [u8]) -> usize {
        unsafe { T::encode_elements_unchecked(sources, target) }
    }
}

/// A `string` is written from its text.
impl Source for &str {
    const SIZE: Option<usize> = None;

    const LEVELS: Option<usize> = Some(0);

    #[inline]
    fn source_len(&self) -> Result<usize, DecodeError> {
        Ok(self.len())
    }

    #[inline]
    unsafe fn encode_source_unchecked(&self, target: &mut [u8]) -> usize {
        debug_assert!(self.len() <= target.len());

        unsafe {
            std::ptr::copy_nonoverlapping(self.as_ptr(), target.as_mut_ptr(), self.len());
        }
        self.len()
    }
}

/// A bitset is written from a borrow of it.
impl Source for &Bitset {
    const SIZE: Option<usize> = None;

    const LEVELS: Option<usize> = Some(0);

    #[inline]
    fn source_len(&self) -> Result<usize, DecodeError> {
        self.element_len()
    }

    #[inline]
    unsafe fn encode_source_unchecked(&self, target: &mut [u8]) -> usize {
        unsafe { self.encode_element_unchecked(target) }
    }
}

/// An array is written from a borrow of the array of the sources of its elements.
impl<S, const N: usize> Source for &[S; N]
where
    S: Source,
{
    const SIZE: Option<usize> = match S::SIZE {
        Some(_) if S::IS_BIT => Some(N.div_ceil(8)),
        Some(size) => Some(size * N),
        None => None,
    };

    const LEVELS: Option<usize> = S::LEVELS;

    #[inline]
    fn source_len(&self) -> Result<usize, DecodeError> {
        array_len(Some(*self))
    }

    #[inline]
    fn source_len_nested(&self, levels: usize) -> Result<usize, DecodeError> {
        array_len_nested(Some(*self), levels)
    }

    #[inline]
    unsafe fn encode_source_unchecked(&self, target: &mut [u8]) -> usize {
        unsafe { encode_tail_array_unchecked(Some(*self), target, 0) }
    }
}

/// An optional value is written from a borrow of the optional source of the value.
///
/// # Note
/// - A value of a type that is never all zeros has no presence byte, like an optional element.
impl<S> Source for &Option<S>
where
    S: Source,
{
    const SIZE: Option<usize> = match S::SIZE {
        Some(size) if S::IS_NEVER_ZERO => Some(size),
        Some(size) => Some(size + 1),
        None => None,
    };

    const LEVELS: Option<usize> = S::LEVELS;

    #[inline]
    fn source_len(&self) -> Result<usize, DecodeError> {
        let value: usize = match self {
            Some(value) => value.source_len()?,
            None => S::SIZE.unwrap_or(0),
        };
        Ok(value + usize::from(!S::IS_NEVER_ZERO))
    }

    #[inline]
    fn source_len_nested(&self, levels: usize) -> Result<usize, DecodeError> {
        let value: usize = match self {
            Some(value) => value.source_len_nested(levels)?,
            None => S::SIZE.unwrap_or(0),
        };
        Ok(value + usize::from(!S::IS_NEVER_ZERO))
    }

    #[inline]
    unsafe fn encode_source_unchecked(&self, target: &mut [u8]) -> usize {
        let offset: usize = usize::from(!S::IS_NEVER_ZERO);
        if offset == 1 {
            unsafe { *target.get_unchecked_mut(0) = u8::from(self.is_some()) };
        }
        let value: &mut [u8] = unsafe { target.get_unchecked_mut(offset..) };
        let len: usize = match self {
            Some(present) => unsafe { present.encode_source_unchecked(value) },
            None => {
                let size: usize = S::SIZE.unwrap_or(0);
                unsafe { value.get_unchecked_mut(..size) }.fill(0);
                size
            }
        };
        offset + len
    }
}

/// A map is written from a borrow of a map of the sources of its keys & its values.
impl<K, V> Source for &BTreeMap<K, V>
where
    K: Source + Ord,
    V: Source,
{
    const SIZE: Option<usize> = None;

    const LEVELS: Option<usize> = most_levels(K::LEVELS, V::LEVELS);

    #[inline]
    fn source_len(&self) -> Result<usize, DecodeError> {
        map_len(Some(*self))
    }

    #[inline]
    fn source_len_nested(&self, levels: usize) -> Result<usize, DecodeError> {
        map_len_nested(Some(*self), levels)
    }

    #[inline]
    unsafe fn encode_source_unchecked(&self, target: &mut [u8]) -> usize {
        unsafe { encode_map_unchecked(Some(*self), target, 0) }
    }
}
