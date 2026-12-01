use crate::Error;
use crate::io::{Element, MAX_NESTED_LEVELS, Source};
use crate::support::{
    elements_len, elements_len_nested, encode_sources_unchecked, is_within_levels, packed_size,
};
use std::fmt::{Debug, Formatter};
use std::marker::PhantomData;
use std::ptr::NonNull;

/// A list of a builder, which is written from the sources of its elements.
///
/// # Note
/// - A list is a slice of the sources, or the elements of the program mapped to their sources.
/// - A mapped list is written straight from the elements, so nothing is collected first.
/// - The elements of a mapped list can be the entries of a log, mapped to their builders.
/// - A slice converts to a list. (ex: `names.as_slice().into()`)
#[must_use]
pub struct List<'a, S> {
    sources: Sources<'a, S>,
}

/// The sources of the elements of a [List].
enum Sources<'a, S> {
    /// A slice of the sources.
    Slice(&'a [S]),

    /// The elements of the program, mapped to their sources.
    Mapped(Mapped<'a, S>),
}

/// The elements of the program with the functions that write them.
///
/// # Note
/// - The functions know the types of the elements & of the function that maps them.
struct Mapped<'a, S> {
    elements: *const (),
    len: usize,
    sources_len: unsafe fn(*const (), usize, usize) -> Result<usize, Error>,
    encode_sources: unsafe fn(*const (), usize, &mut [u8], usize) -> usize,
    marker: PhantomData<&'a [S]>,
}

impl<'a, S> List<'a, S> {
    //! Construction

    /// Creates the list of the `elements` of the program, where `map` gives the source of each.
    ///
    /// # Note
    /// - The `map` function can't capture anything, since the list only keeps its type.
    /// - A capture is an error when the code is built, but not when it is only checked.
    /// - So `map` is a closure that only uses its element, or a function like `String::as_str`.
    /// - The elements are mapped twice when the list is written, for the length & the bytes.
    ///
    /// # Safety
    /// The `map` function must give a source that encodes the same way each time it maps an element.
    #[inline]
    pub unsafe fn mapped<T, F>(elements: &'a [T], map: F) -> Self
    where
        S: Source,
        T: Sync + 'a,
        F: Fn(&'a T) -> S + Sync + 'a,
    {
        const {
            assert!(
                size_of::<F>() == 0 && !std::mem::needs_drop::<F>(),
                "the `map` function of a list can't capture anything"
            )
        };

        // - The function has no size, so a borrow of it is made from nothing to write the list.
        // - Forgetting it keeps that value alive. (like a leaked `Box` of no size)
        std::mem::forget(map);
        Self {
            sources: Sources::Mapped(Mapped {
                elements: elements.as_ptr().cast::<()>(),
                len: elements.len(),
                sources_len: Mapped::<'a, S>::sources_len::<T, F>,
                encode_sources: Mapped::<'a, S>::encode_sources::<T, F>,
                marker: PhantomData,
            }),
        }
    }
}

impl<'a, S> From<&'a [S]> for List<'a, S> {
    #[inline]
    fn from(sources: &'a [S]) -> Self {
        Self {
            sources: Sources::Slice(sources),
        }
    }
}

impl<'a, S, const N: usize> From<&'a [S; N]> for List<'a, S> {
    #[inline]
    fn from(sources: &'a [S; N]) -> Self {
        Self::from(sources.as_slice())
    }
}

impl<'a, S> From<&'a Vec<S>> for List<'a, S> {
    #[inline]
    fn from(sources: &'a Vec<S>) -> Self {
        Self::from(sources.as_slice())
    }
}

impl<S> Default for List<'_, S> {
    #[inline]
    fn default() -> Self {
        Self {
            sources: Sources::Slice(&[]),
        }
    }
}

impl<S> Copy for List<'_, S> {}

impl<S> Clone for List<'_, S> {
    #[inline]
    fn clone(&self) -> Self {
        *self
    }
}

impl<S> Copy for Sources<'_, S> {}

impl<S> Clone for Sources<'_, S> {
    #[inline]
    fn clone(&self) -> Self {
        *self
    }
}

impl<S> Copy for Mapped<'_, S> {}

impl<S> Clone for Mapped<'_, S> {
    #[inline]
    fn clone(&self) -> Self {
        *self
    }
}

// SAFETY:
// - A slice of sources is sent & shared like a borrow of it, so the sources must be `Sync`.
// - A mapped list is only made from elements & a function that are `Sync`.
// - A mapped list creates its sources on the thread that writes it.
unsafe impl<S> Send for List<'_, S> where S: Sync {}

// SAFETY: See the `Send` impl.
unsafe impl<S> Sync for List<'_, S> where S: Sync {}

impl<S> List<'_, S>
where
    S: Source,
{
    //! Encoding

    /// Gets the encoded length, with every level left for each element.
    ///
    /// # Note
    /// - Back-to-back elements aren't mapped, since their length is their count times their size.
    /// - Elements of a type with more levels than a value nests are mapped, for their levels.
    ///
    /// # Errors
    /// - An element can't be encoded.
    /// - A list of variable-size elements would be more than `u32::MAX` bytes.
    #[inline]
    pub(crate) fn encoded_len(&self) -> Result<usize, Error> {
        match self.sources {
            Sources::Slice(sources) => elements_len::<S, _>(sources.iter()),
            Sources::Mapped(mapped) => match packed_size::<S>() {
                Some(size) if is_within_levels(MAX_NESTED_LEVELS, S::Native::LEVELS) => {
                    mapped.len.checked_mul(size).ok_or(Error::TooLarge)
                }
                _ => unsafe {
                    (mapped.sources_len)(mapped.elements, mapped.len, MAX_NESTED_LEVELS)
                },
            },
        }
    }

    /// Gets the encoded length, with the `levels` that are left for each element.
    ///
    /// # Note
    /// - The levels of an element are only counted when the most levels of its type don't fit.
    ///
    /// # Errors
    /// - An element can't be encoded or needs more than the `levels`.
    /// - A list of variable-size elements would be more than `u32::MAX` bytes.
    #[inline]
    pub(crate) fn encoded_len_nested(&self, levels: usize) -> Result<usize, Error> {
        if is_within_levels(levels, S::Native::LEVELS) {
            return self.encoded_len();
        }
        match self.sources {
            Sources::Slice(sources) => elements_len_nested::<S, _>(sources.iter(), levels),
            Sources::Mapped(mapped) => unsafe {
                (mapped.sources_len)(mapped.elements, mapped.len, levels)
            },
        }
    }

    /// Writes the list at the `offset`. Returns the offset after it.
    ///
    /// # Safety
    /// - The encoding of the list must be within the `bytes`.
    /// - The length of the encoding must be one that [Self::encoded_len] gives.
    #[inline]
    pub(crate) unsafe fn encode_unchecked(&self, bytes: &mut [u8], offset: usize) -> usize {
        match self.sources {
            Sources::Slice(sources) if packed_size::<S>().is_some() => {
                let target: &mut [u8] = unsafe { bytes.get_unchecked_mut(offset..) };
                offset + unsafe { S::encode_sources_unchecked(sources, target) }
            }
            Sources::Slice(sources) => unsafe {
                encode_sources_unchecked::<S, _>(sources.iter(), bytes, offset)
            },
            Sources::Mapped(mapped) => unsafe {
                (mapped.encode_sources)(mapped.elements, mapped.len, bytes, offset)
            },
        }
    }
}

impl<'a, S> Mapped<'a, S>
where
    S: Source,
{
    //! Mapped Elements

    /// Gets the slice of the `len` `elements` & the function that maps them.
    ///
    /// # Safety
    /// - The `elements` & the `len` must be a slice of `T` that is borrowed for `'a`.
    /// - `F` must have no size, & a value of `F` must have been forgotten.
    /// - So a borrow of a value of `F` is valid.
    #[inline(always)]
    unsafe fn parts<T, F>(elements: *const (), len: usize) -> (&'a [T], &'a F)
    where
        T: 'a,
        F: 'a,
    {
        debug_assert!(size_of::<F>() == 0);

        let elements: &'a [T] = unsafe { std::slice::from_raw_parts(elements.cast::<T>(), len) };
        let map: &'a F = unsafe { NonNull::<F>::dangling().as_ref() };
        (elements, map)
    }

    /// Gets the encoded length of the `len` `elements`, with the `levels` that are left for each.
    ///
    /// # Safety
    /// The `elements`, the `len` & `F` must be valid for [Self::parts].
    unsafe fn sources_len<T, F>(
        elements: *const (),
        len: usize,
        levels: usize,
    ) -> Result<usize, Error>
    where
        T: 'a,
        F: Fn(&'a T) -> S + 'a,
    {
        let (elements, map): (&'a [T], &'a F) = unsafe { Self::parts(elements, len) };
        elements_len_nested::<S, _>(elements.iter().map(map), levels)
    }

    /// Writes the list of the `len` `elements` at the `offset`. Returns the offset after it.
    ///
    /// # Safety
    /// - The `elements`, the `len` & `F` must be valid for [Self::parts].
    /// - The encoding of the list must be within the `bytes`.
    /// - The length of the encoding must be one that [Self::sources_len] gives.
    unsafe fn encode_sources<T, F>(
        elements: *const (),
        len: usize,
        bytes: &mut [u8],
        offset: usize,
    ) -> usize
    where
        T: 'a,
        F: Fn(&'a T) -> S + 'a,
    {
        let (elements, map): (&'a [T], &'a F) = unsafe { Self::parts(elements, len) };
        unsafe { encode_sources_unchecked::<S, _>(elements.iter().map(map), bytes, offset) }
    }
}

unsafe impl<S> Source for List<'_, S>
where
    S: Source,
{
    type Native = Vec<S::Native>;

    #[inline]
    fn source_len(&self) -> Result<usize, Error> {
        self.encoded_len()
    }

    #[inline]
    fn source_len_nested(&self, levels: usize) -> Result<usize, Error> {
        self.encoded_len_nested(levels)
    }

    #[inline]
    unsafe fn encode_source_unchecked(&self, target: &mut [u8]) -> usize {
        unsafe { self.encode_unchecked(target, 0) }
    }
}

impl<S> Debug for List<'_, S>
where
    S: Debug,
{
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        match self.sources {
            Sources::Slice(sources) => f.debug_list().entries(sources).finish(),
            Sources::Mapped(mapped) => f
                .debug_struct("List")
                .field("len", &mapped.len)
                .finish_non_exhaustive(),
        }
    }
}
