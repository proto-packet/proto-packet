use crate::Error;
use crate::io::{MAX_NESTED_LEVELS, Source};
use crate::support::{elements_len_nested, encode_sources_unchecked};
use std::collections::BTreeSet;
use std::fmt::{Debug, Formatter};
use std::marker::PhantomData;
use std::ptr::NonNull;

/// A set of a builder, which is written from the sources of its elements.
///
/// # Note
/// - A set is a slice of the elements, a borrow of a `BTreeSet`, or a mapped set of the program.
/// - A mapped set is the set of the program with a function that maps each element to its source.
/// - A slice & a mapped set aren't collected first, so their elements must be in order.
/// - An element is in the order of its type: the order of a native element, & of a `&str`'s text.
/// - Elements that aren't each before the next are an error when the set is written.
#[must_use]
pub struct Set<'a, S> {
    elements: Elements<'a, S>,
}

/// The elements of a [Set].
enum Elements<'a, S> {
    /// A slice of the elements, in their order.
    Slice(&'a [S]),

    /// A borrow of a set.
    Tree(&'a BTreeSet<S>),

    /// The set of the program, mapped to the sources of its elements.
    Mapped(Mapped<'a, S>),
}

/// The set of the program with the functions that write it.
///
/// # Note
/// - The functions know the types of the elements & of the function that maps them.
struct Mapped<'a, S> {
    set: *const (),
    len: usize,
    elements_len: unsafe fn(*const (), usize) -> Result<usize, Error>,
    encode_elements: unsafe fn(*const (), &mut [u8], usize) -> usize,
    marker: PhantomData<&'a S>,
}

impl<'a, S> Set<'a, S> {
    //! Construction

    /// Creates the set of the program's `set`, where `map_element` gives each element its source.
    ///
    /// # Note
    /// - The `map_element` function can't capture anything, since the set only keeps its type.
    /// - A capture is an error when the code is built, but not when it is only checked.
    /// - So `map_element` is like `|name: &String| name.as_str()`.
    /// - Each element is mapped more than once to write the set: for the order, lengths & bytes.
    ///
    /// # Safety
    /// The `map_element` function must give sources that encode the same way each time.
    #[inline]
    pub unsafe fn mapped<P, F>(set: &'a BTreeSet<P>, map_element: F) -> Self
    where
        S: Source + Ord,
        P: Sync + 'a,
        F: Fn(&'a P) -> S + Sync + 'a,
    {
        const {
            assert!(
                size_of::<F>() == 0 && !std::mem::needs_drop::<F>(),
                "the function of a mapped set can't capture anything"
            )
        };

        // - The function has no size, so a borrow of it is made from nothing to write the set.
        // - Forgetting it keeps that value alive. (like a leaked `Box` of no size)
        std::mem::forget(map_element);
        Self {
            elements: Elements::Mapped(Mapped {
                set: std::ptr::from_ref(set).cast::<()>(),
                len: set.len(),
                elements_len: Mapped::<'a, S>::elements_len::<P, F>,
                encode_elements: Mapped::<'a, S>::encode_elements::<P, F>,
                marker: PhantomData,
            }),
        }
    }
}

impl<'a, S> From<&'a [S]> for Set<'a, S> {
    #[inline]
    fn from(elements: &'a [S]) -> Self {
        Self {
            elements: Elements::Slice(elements),
        }
    }
}

impl<'a, S, const N: usize> From<&'a [S; N]> for Set<'a, S> {
    #[inline]
    fn from(elements: &'a [S; N]) -> Self {
        Self::from(elements.as_slice())
    }
}

impl<'a, S> From<&'a Vec<S>> for Set<'a, S> {
    #[inline]
    fn from(elements: &'a Vec<S>) -> Self {
        Self::from(elements.as_slice())
    }
}

impl<'a, S> From<&'a BTreeSet<S>> for Set<'a, S> {
    #[inline]
    fn from(set: &'a BTreeSet<S>) -> Self {
        Self {
            elements: Elements::Tree(set),
        }
    }
}

impl<S> Default for Set<'_, S> {
    #[inline]
    fn default() -> Self {
        Self {
            elements: Elements::Slice(&[]),
        }
    }
}

impl<S> Copy for Set<'_, S> {}

impl<S> Clone for Set<'_, S> {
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
// - Elements & a borrowed set are shared like a borrow, so the elements must be `Sync`.
// - A mapped set is only made from a set & a function of no size that are `Sync`.
// - A mapped set creates its sources on the thread that writes it.
unsafe impl<S> Send for Set<'_, S> where S: Sync {}

// SAFETY: See the `Send` impl.
unsafe impl<S> Sync for Set<'_, S> where S: Sync {}

impl<S> Copy for Elements<'_, S> {}

impl<S> Clone for Elements<'_, S> {
    #[inline]
    fn clone(&self) -> Self {
        *self
    }
}

impl<S> Set<'_, S> {
    //! Properties

    /// Gets the number of elements.
    #[must_use]
    pub fn len(&self) -> usize {
        match self.elements {
            Elements::Slice(elements) => elements.len(),
            Elements::Tree(set) => set.len(),
            Elements::Mapped(mapped) => mapped.len,
        }
    }

    /// Checks if there are no elements.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

impl<S> Set<'_, S>
where
    S: Source + Ord,
{
    //! Encoding

    /// Gets the encoded length, with every level left for each element.
    ///
    /// # Errors
    /// - An element can't be encoded.
    /// - The elements of a slice or of a mapped set aren't in order.
    /// - A set of variable-size elements would be more than `u32::MAX` bytes.
    #[inline]
    pub(crate) fn encoded_len(&self) -> Result<usize, Error> {
        self.encoded_len_nested(MAX_NESTED_LEVELS)
    }

    /// Gets the encoded length, with the `levels` that are left for each element.
    ///
    /// # Note
    /// - A set isn't a level, so its elements have the `levels` of what holds it.
    ///
    /// # Errors
    /// - An element can't be encoded or needs more than the `levels`.
    /// - The elements of a slice or of a mapped set aren't in order.
    /// - A set of variable-size elements would be more than `u32::MAX` bytes.
    pub(crate) fn encoded_len_nested(&self, levels: usize) -> Result<usize, Error> {
        match self.elements {
            Elements::Slice(elements) => {
                if !elements.is_sorted_by(|a: &S, b: &S| a < b) {
                    return Err(Error::InvalidSet);
                }
                elements_len_nested::<S, _>(elements.iter(), levels)
            }
            Elements::Tree(set) => elements_len_nested::<S, _>(set.iter(), levels),
            Elements::Mapped(mapped) => unsafe { (mapped.elements_len)(mapped.set, levels) },
        }
    }

    /// Writes the set at the `offset`. Returns the offset after it.
    ///
    /// # Note
    /// - A set is written as the list of its elements, & an empty set as nothing.
    ///
    /// # Safety
    /// - The encoding of the set must be within the `bytes`.
    /// - The length of the encoding must be one that [Self::encoded_len] gives.
    pub(crate) unsafe fn encode_unchecked(&self, bytes: &mut [u8], offset: usize) -> usize {
        match self.elements {
            Elements::Slice(elements) => unsafe {
                encode_sources_unchecked::<S, _>(elements.iter(), bytes, offset)
            },
            Elements::Tree(set) => unsafe {
                encode_sources_unchecked::<S, _>(set.iter(), bytes, offset)
            },
            Elements::Mapped(mapped) => unsafe {
                (mapped.encode_elements)(mapped.set, bytes, offset)
            },
        }
    }
}

impl<'a, S> Mapped<'a, S>
where
    S: Source + Ord,
{
    //! Mapped Elements

    /// Gets the set of the program & the function that maps its elements.
    ///
    /// # Safety
    /// - The `set` must be a `BTreeSet<P>` that is borrowed for `'a`.
    /// - `F` must have no size, & a value of `F` must have been forgotten.
    /// - So a borrow of a value of `F` is valid.
    #[inline(always)]
    unsafe fn parts<P, F>(set: *const ()) -> (&'a BTreeSet<P>, &'a F)
    where
        P: 'a,
        F: 'a,
    {
        debug_assert!(size_of::<F>() == 0);

        let set: &'a BTreeSet<P> = unsafe { &*set.cast::<BTreeSet<P>>() };
        let map_element: &'a F = unsafe { NonNull::<F>::dangling().as_ref() };
        (set, map_element)
    }

    /// Gets the encoded length of the mapped `set`, with the `levels` left for each element.
    ///
    /// # Errors
    /// Returns an error if the mapped elements aren't in order, or if the set can't be encoded.
    ///
    /// # Safety
    /// The `set` & `F` must be valid for [Self::parts].
    unsafe fn elements_len<P, F>(set: *const (), levels: usize) -> Result<usize, Error>
    where
        P: 'a,
        F: Fn(&'a P) -> S + 'a,
    {
        let (set, map_element): (&'a BTreeSet<P>, &'a F) = unsafe { Self::parts(set) };
        if !set
            .iter()
            .map(map_element)
            .is_sorted_by(|a: &S, b: &S| a < b)
        {
            return Err(Error::InvalidSet);
        }
        elements_len_nested::<S, _>(set.iter().map(map_element), levels)
    }

    /// Writes the mapped `set` at the `offset`. Returns the offset after it.
    ///
    /// # Safety
    /// - The `set` & `F` must be valid for [Self::parts].
    /// - The encoding of the set must be within the `bytes`.
    /// - The length of the encoding must be one that [Self::elements_len] gives.
    unsafe fn encode_elements<P, F>(set: *const (), bytes: &mut [u8], offset: usize) -> usize
    where
        P: 'a,
        F: Fn(&'a P) -> S + 'a,
    {
        let (set, map_element): (&'a BTreeSet<P>, &'a F) = unsafe { Self::parts(set) };
        unsafe { encode_sources_unchecked::<S, _>(set.iter().map(map_element), bytes, offset) }
    }
}

unsafe impl<S> Source for Set<'_, S>
where
    S: Source + Ord,
{
    type Native = BTreeSet<S::Native>;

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

impl<S> Debug for Set<'_, S>
where
    S: Debug,
{
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        match self.elements {
            Elements::Slice(elements) => f.debug_set().entries(elements).finish(),
            Elements::Tree(set) => Debug::fmt(set, f),
            Elements::Mapped(mapped) => f
                .debug_struct("Set")
                .field("len", &mapped.len)
                .finish_non_exhaustive(),
        }
    }
}
