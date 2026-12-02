use crate::io::{Element, SetRef, SetViewIter};
use std::borrow::Borrow;
use std::collections::BTreeSet;
use std::fmt::{Debug, Formatter};

/// The elements of any form of a set.
#[must_use]
pub enum SetView<'a, T> {
    /// A native set.
    Native(&'a BTreeSet<T>),

    /// An encoded set.
    Encoded(SetRef<'a, T>),
}

impl<'a, T> From<&'a BTreeSet<T>> for SetView<'a, T> {
    fn from(value: &'a BTreeSet<T>) -> Self {
        Self::Native(value)
    }
}

impl<'a, T> From<SetRef<'a, T>> for SetView<'a, T> {
    fn from(value: SetRef<'a, T>) -> Self {
        Self::Encoded(value)
    }
}

impl<T> Copy for SetView<'_, T> {}

impl<T> Clone for SetView<'_, T> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<T> Eq for SetView<'_, T> where T: Element {}

impl<T> PartialEq for SetView<'_, T>
where
    T: Element,
{
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Native(a), Self::Native(b)) => a == b,
            (Self::Native(a), Self::Encoded(b)) | (Self::Encoded(b), Self::Native(a)) => {
                a.len() == b.len()
                    && a.iter()
                        .zip(b.iter())
                        .all(|(a, b): (&T, T::Ref<'_>)| a.eq_element(b))
            }
            (Self::Encoded(a), Self::Encoded(b)) => a == b,
        }
    }
}

impl<'a, T> SetView<'a, T>
where
    T: Element,
{
    //! Properties

    /// Gets the number of elements.
    #[must_use]
    pub fn len(&self) -> usize {
        match self {
            Self::Native(native) => native.len(),
            Self::Encoded(encoded) => encoded.len(),
        }
    }

    /// Checks if the set has no elements.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        match self {
            Self::Native(native) => native.is_empty(),
            Self::Encoded(encoded) => encoded.is_empty(),
        }
    }

    /// Checks if the set has the `element`.
    #[must_use]
    pub fn contains(&self, element: &T) -> bool {
        match self {
            Self::Native(native) => native.contains(element),
            Self::Encoded(encoded) => encoded.contains(element),
        }
    }

    /// Checks if the set has the `element`, which an element borrows as. (ex: a `&str`)
    #[must_use]
    pub fn contains_borrowed<Q>(&self, element: &Q) -> bool
    where
        Q: Ord + ?Sized,
        T: Borrow<Q> + Ord,
        T::Ref<'a>: Borrow<Q>,
    {
        match self {
            Self::Native(native) => native.contains(element),
            Self::Encoded(encoded) => encoded.contains_borrowed(element),
        }
    }

    /// Gets the iterator of the elements, in their order.
    pub fn iter(&self) -> SetViewIter<'a, T> {
        match self {
            Self::Native(native) => SetViewIter::Native(native.iter()),
            Self::Encoded(encoded) => SetViewIter::Encoded(encoded.iter()),
        }
    }
}

impl<'a, T> IntoIterator for SetView<'a, T>
where
    T: Element,
{
    type Item = T::View<'a>;
    type IntoIter = SetViewIter<'a, T>;

    fn into_iter(self) -> SetViewIter<'a, T> {
        self.iter()
    }
}

impl<T> Debug for SetView<'_, T>
where
    T: Debug,
{
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Native(native) => f.debug_tuple("Native").field(native).finish(),
            Self::Encoded(encoded) => f.debug_tuple("Encoded").field(encoded).finish(),
        }
    }
}
