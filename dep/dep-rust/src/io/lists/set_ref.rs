use crate::Error;
use crate::io::{Element, ListIter, ListRef, Lookup};
use alloc::collections::BTreeSet;
use core::cmp::Ordering;
use core::fmt::{Debug, Formatter};
use core::hash::{Hash, Hasher};
use core::marker::PhantomData;

/// An encoded set.
///
/// # Note
/// - A set is the list of its elements, which are strictly increasing.
/// - So an element is found by a binary search.
/// - A set has one encoding, so two sets are equal when their bytes are.
#[must_use]
pub struct SetRef<'a, T> {
    bytes: &'a [u8],
    element: PhantomData<fn() -> T>,
}

impl<T> SetRef<'_, T>
where
    T: Element,
{
    //! Validation

    /// Validates the `bytes` of a set.
    ///
    /// # Errors
    /// Returns an error if the `bytes` are not a valid encoding.
    pub fn validate(bytes: &[u8]) -> Result<(), Error> {
        ListRef::<T>::validate(bytes)?;
        Self::check_order(bytes)
    }

    /// Validates the `bytes` of a set, with the `levels` that are left for each element.
    ///
    /// # Note
    /// - A set isn't a level, so its elements have the `levels` of what holds it.
    ///
    /// # Errors
    /// Returns an error if the `bytes` are not a valid encoding, or need more than the `levels`.
    pub fn validate_nested(bytes: &[u8], levels: usize) -> Result<(), Error> {
        ListRef::<T>::validate_nested(bytes, levels)?;
        Self::check_order(bytes)
    }

    /// Checks that the elements of the valid list of the `bytes` are strictly increasing.
    fn check_order(bytes: &[u8]) -> Result<(), Error> {
        if unsafe { ListRef::<T>::new_unchecked(bytes) }.is_strictly_increasing() {
            Ok(())
        } else {
            Err(Error::InvalidSet)
        }
    }
}

impl<'a, T> SetRef<'a, T>
where
    T: Element,
{
    //! Construction

    /// Creates a new ref with the `bytes`.
    ///
    /// # Errors
    /// Returns an error if the `bytes` are not a valid encoding.
    pub fn new(bytes: &'a [u8]) -> Result<Self, Error> {
        Self::validate(bytes)?;
        Ok(unsafe { Self::new_unchecked(bytes) })
    }

    /// Creates a new ref with the `bytes`, without validating them.
    ///
    /// # Safety
    /// The `bytes` must be a valid encoding.
    pub const unsafe fn new_unchecked(bytes: &'a [u8]) -> Self {
        Self {
            bytes,
            element: PhantomData,
        }
    }
}

impl<T> Copy for SetRef<'_, T> {}

impl<T> Clone for SetRef<'_, T> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<T> Eq for SetRef<'_, T> {}

impl<T> PartialEq for SetRef<'_, T> {
    fn eq(&self, other: &Self) -> bool {
        self.bytes == other.bytes
    }
}

impl<T> Default for SetRef<'_, T> {
    #[inline]
    fn default() -> Self {
        Self {
            bytes: &[],
            element: PhantomData,
        }
    }
}

impl<T> AsRef<[u8]> for SetRef<'_, T> {
    #[inline]
    fn as_ref(&self) -> &[u8] {
        self.bytes
    }
}

impl<T> Ord for SetRef<'_, T>
where
    T: Element,
{
    fn cmp(&self, other: &Self) -> Ordering {
        <BTreeSet<T> as Element>::cmp_refs(*self, *other)
    }
}

impl<T> PartialOrd for SetRef<'_, T>
where
    T: Element,
{
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl<T> Hash for SetRef<'_, T> {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.bytes.hash(state);
    }
}

impl<'a, T> SetRef<'a, T>
where
    T: Element,
{
    //! Properties

    /// Gets the encoded bytes.
    #[must_use]
    pub const fn as_bytes(&self) -> &'a [u8] {
        self.bytes
    }

    /// Gets the number of elements.
    #[must_use]
    pub fn len(&self) -> usize {
        self.elements().len()
    }

    /// Checks if the set has no elements.
    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.bytes.is_empty()
    }

    /// Gets the elements as a list, which are strictly increasing.
    pub const fn elements(&self) -> ListRef<'a, T> {
        unsafe { ListRef::new_unchecked(self.bytes) }
    }
}

impl<'a, T> SetRef<'a, T>
where
    T: Element,
{
    //! Elements

    /// Checks if the set has the `element`.
    ///
    /// # Note
    /// - The `element` is any value that finds an element. (ex: a `str` for a `String` element)
    #[must_use]
    pub fn contains<Q>(&self, element: &Q) -> bool
    where
        Q: Lookup<T> + ?Sized,
    {
        element.index_in(self.elements()).is_some()
    }

    /// Checks if the set has the read `element`.
    #[must_use]
    pub fn contains_ref(&self, element: T::Ref<'_>) -> bool {
        self.elements()
            .search(|probe: T::Ref<'a>| T::cmp_refs(probe, element))
            .is_ok()
    }

    /// Gets the iterator of the elements, in their order.
    pub fn iter(&self) -> ListIter<'a, T> {
        self.elements().iter()
    }

    /// Decodes the set.
    #[must_use]
    pub fn decode(&self) -> BTreeSet<T> {
        self.iter().map(T::decode_element).collect()
    }
}

impl<'a, T> IntoIterator for SetRef<'a, T>
where
    T: Element,
{
    type Item = T::Ref<'a>;
    type IntoIter = ListIter<'a, T>;

    fn into_iter(self) -> ListIter<'a, T> {
        self.iter()
    }
}

impl<T> Debug for SetRef<'_, T> {
    fn fmt(&self, f: &mut Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("SetRef")
            .field("bytes", &self.bytes)
            .finish()
    }
}
