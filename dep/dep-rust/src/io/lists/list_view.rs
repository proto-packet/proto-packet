use crate::io::{Element, ListRef, ListViewIter};
use alloc::vec::Vec;
use core::fmt::{Debug, Formatter};

/// The elements of any form of a list.
#[must_use]
pub enum ListView<'a, T> {
    /// A native list.
    Native(&'a [T]),

    /// An encoded list.
    Encoded(ListRef<'a, T>),
}

impl<'a, T> From<&'a [T]> for ListView<'a, T> {
    fn from(value: &'a [T]) -> Self {
        Self::Native(value)
    }
}

impl<'a, T> From<&'a Vec<T>> for ListView<'a, T> {
    fn from(value: &'a Vec<T>) -> Self {
        Self::Native(value.as_slice())
    }
}

impl<'a, T> From<ListRef<'a, T>> for ListView<'a, T> {
    fn from(value: ListRef<'a, T>) -> Self {
        Self::Encoded(value)
    }
}

impl<T> Copy for ListView<'_, T> {}

impl<T> Clone for ListView<'_, T> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<T> Eq for ListView<'_, T> where T: Element {}

impl<T> PartialEq for ListView<'_, T>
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

impl<'a, T> ListView<'a, T>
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

    /// Checks if the list has no elements.
    #[must_use]
    pub const fn is_empty(&self) -> bool {
        match self {
            Self::Native(native) => native.is_empty(),
            Self::Encoded(encoded) => encoded.is_empty(),
        }
    }

    /// Gets the element at the `index`.
    #[must_use]
    pub fn get(&self, index: usize) -> Option<T::View<'a>> {
        match self {
            Self::Native(native) => native.get(index).map(T::element_view),
            Self::Encoded(encoded) => encoded.get(index).map(T::ref_view),
        }
    }

    /// Gets the iterator of the elements.
    pub fn iter(&self) -> ListViewIter<'a, T> {
        match self {
            Self::Native(native) => ListViewIter::Native(native.iter()),
            Self::Encoded(encoded) => ListViewIter::Encoded(encoded.iter()),
        }
    }
}

impl<'a, T> IntoIterator for ListView<'a, T>
where
    T: Element,
{
    type Item = T::View<'a>;
    type IntoIter = ListViewIter<'a, T>;

    fn into_iter(self) -> ListViewIter<'a, T> {
        self.iter()
    }
}

impl<T> Debug for ListView<'_, T>
where
    T: Debug,
{
    fn fmt(&self, f: &mut Formatter<'_>) -> core::fmt::Result {
        match self {
            Self::Native(native) => f.debug_tuple("Native").field(native).finish(),
            Self::Encoded(encoded) => f.debug_tuple("Encoded").field(encoded).finish(),
        }
    }
}
