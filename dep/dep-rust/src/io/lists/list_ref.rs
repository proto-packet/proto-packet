use crate::Error;
use crate::io::{ArrayElements, BitsetRef, Element, ListIter};
use crate::support::{check_len, check_struct_len, decode_u32_unchecked, is_within_levels};
use alloc::vec::Vec;
use core::cmp::Ordering;
use core::fmt::{Debug, Formatter};
use core::hash::{Hash, Hasher};
use core::marker::PhantomData;

/// An encoded list.
///
/// # Note
/// - Fixed-size elements are back to back, so their count comes from the length of the bytes.
/// - A `bool` element is a bit, so a list of them is stored like a bitset.
/// - Variable-size elements follow their count and an end for each element except the last.
/// - Elements of no size are stored like variable-size elements.
/// - The count of elements of no size can't come from the length of the bytes.
/// - A list has one encoding, so two lists are equal when their bytes are.
#[must_use]
pub struct ListRef<'a, T> {
    bytes: &'a [u8],
    element: PhantomData<fn() -> T>,
}

impl<T> ListRef<'_, T>
where
    T: Element,
{
    //! Layout

    /// The size of each element when the elements are back to back, or `None` after their count.
    ///
    /// # Note
    /// - The size is never 0, since the count of elements of no size can't come from the length.
    /// - Elements of no size follow their count, like variable-size elements.
    /// - So the ends of elements of no size bound their count by the length of the bytes.
    /// - Bit elements are stored like a bitset, so they have no size here.
    pub(crate) const PACKED_SIZE: Option<usize> = match T::SIZE {
        Some(_) if T::IS_BIT => None,
        Some(0) | None => None,
        Some(size) => Some(size),
    };

    /// The size of the count of a list that stores it.
    pub(crate) const COUNT_SIZE: usize = 4;
}

impl<T> ListRef<'_, T>
where
    T: Element,
{
    //! Validation

    /// Validates the `bytes` of a list.
    ///
    /// # Errors
    /// Returns an error if the `bytes` are not a valid encoding.
    pub fn validate(bytes: &[u8]) -> Result<(), Error> {
        if T::IS_BIT {
            return BitsetRef::validate(bytes);
        }
        match Self::PACKED_SIZE {
            Some(size) => Self::validate_packed(bytes, size, T::validate_elements),
            None => match Self::counted(bytes)? {
                Some(elements) => elements.validate(),
                None => Ok(()),
            },
        }
    }

    /// Validates the `bytes` of a list, with the `levels` that are left for each element.
    ///
    /// # Note
    /// - A list isn't a level, so its elements have the `levels` of what holds it.
    /// - The levels of an element are only counted when the most levels of its type don't fit.
    ///
    /// # Errors
    /// - The `bytes` are not a valid encoding.
    /// - An element needs more than the `levels`.
    pub fn validate_nested(bytes: &[u8], levels: usize) -> Result<(), Error> {
        if T::IS_BIT || is_within_levels(levels, T::LEVELS) {
            return Self::validate(bytes);
        }
        match Self::PACKED_SIZE {
            Some(size) => Self::validate_packed(bytes, size, |elements: &[u8]| {
                elements
                    .chunks_exact(size)
                    .try_for_each(|element: &[u8]| T::validate_nested_element(element, levels))
            }),
            None => match Self::counted(bytes)? {
                Some(elements) => elements.validate_nested(levels),
                None => Ok(()),
            },
        }
    }

    /// Validates the `bytes` of a list of back-to-back elements of the `size`, with `validate_all`.
    #[inline]
    fn validate_packed<F>(bytes: &[u8], size: usize, validate_all: F) -> Result<(), Error>
    where
        F: FnOnce(&[u8]) -> Result<(), Error>,
    {
        if bytes.len().is_multiple_of(size) {
            validate_all(bytes)
        } else {
            Err(Error::InvalidList)
        }
    }

    /// Gets the elements after the count of the `bytes` of a list that stores its count.
    ///
    /// # Note
    /// - The elements are stored like an array of the count.
    /// - A list without elements has no bytes and no count.
    ///
    /// # Errors
    /// Returns an error if the `bytes` are shorter than the count, or if the count is 0.
    #[inline]
    fn counted(bytes: &[u8]) -> Result<Option<ArrayElements<'_, T>>, Error> {
        if bytes.is_empty() {
            return Ok(None);
        }
        check_struct_len(bytes.len())?;
        check_len(bytes, Self::COUNT_SIZE)?;
        let count: usize = unsafe { decode_u32_unchecked(bytes, 0) } as usize;
        if count == 0 {
            return Err(Error::InvalidList);
        }
        let elements: &[u8] = unsafe { bytes.get_unchecked(Self::COUNT_SIZE..) };
        Ok(Some(ArrayElements::new_counted(elements, count)))
    }
}

impl<'a, T> ListRef<'a, T>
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
        Ok(Self {
            bytes,
            element: PhantomData,
        })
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

impl<T> Copy for ListRef<'_, T> {}

impl<T> Clone for ListRef<'_, T> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<T> Eq for ListRef<'_, T> {}

impl<T> PartialEq for ListRef<'_, T> {
    fn eq(&self, other: &Self) -> bool {
        self.bytes == other.bytes
    }
}

impl<T> Default for ListRef<'_, T> {
    #[inline]
    fn default() -> Self {
        Self {
            bytes: &[],
            element: PhantomData,
        }
    }
}

impl<T> AsRef<[u8]> for ListRef<'_, T> {
    #[inline]
    fn as_ref(&self) -> &[u8] {
        self.bytes
    }
}

impl<T> Ord for ListRef<'_, T>
where
    T: Element,
{
    fn cmp(&self, other: &Self) -> Ordering {
        <Vec<T> as Element>::cmp_refs(*self, *other)
    }
}

impl<T> PartialOrd for ListRef<'_, T>
where
    T: Element,
{
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl<T> Hash for ListRef<'_, T> {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.bytes.hash(state);
    }
}

impl<'a, T> ListRef<'a, T>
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
        if T::IS_BIT {
            return unsafe { BitsetRef::new_unchecked(self.bytes) }.len();
        }
        match Self::PACKED_SIZE {
            Some(size) => self.bytes.len() / size,
            None if self.bytes.is_empty() => 0,
            None => unsafe { decode_u32_unchecked(self.bytes, 0) as usize },
        }
    }

    /// Checks if the list has no elements.
    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.bytes.is_empty()
    }

    /// Gets the element at the `index`.
    #[must_use]
    pub fn get(&self, index: usize) -> Option<T::Ref<'a>> {
        if index < self.len() {
            Some(unsafe { self.get_unchecked(index) })
        } else {
            None
        }
    }

    /// Gets the element at the `index`, without checking the `index`.
    ///
    /// # Safety
    /// The `index` must be less than the number of elements.
    #[must_use]
    pub unsafe fn get_unchecked(&self, index: usize) -> T::Ref<'a> {
        unsafe { T::read_element_unchecked(self.element_bytes_unchecked(index)) }
    }

    /// Gets the bytes of the element at the `index`, without checking the `index`.
    ///
    /// # Note
    /// - A bit element is the byte it is on its own.
    ///
    /// # Safety
    /// The `index` must be less than the number of elements.
    #[inline]
    pub(crate) unsafe fn element_bytes_unchecked(&self, index: usize) -> &'a [u8] {
        if T::IS_BIT {
            let bits: BitsetRef<'a> = unsafe { BitsetRef::new_unchecked(self.bytes) };
            let elements: ArrayElements<'a, T> = ArrayElements::new(bits.as_bytes(), bits.len());
            return unsafe { elements.element_bytes_unchecked(index) };
        }
        match Self::PACKED_SIZE {
            Some(size) => unsafe { self.bytes.get_unchecked(index * size..(index + 1) * size) },
            None => unsafe {
                let count: usize = decode_u32_unchecked(self.bytes, 0) as usize;
                let elements: &'a [u8] = self.bytes.get_unchecked(Self::COUNT_SIZE..);
                ArrayElements::<T>::new_counted(elements, count).element_bytes_unchecked(index)
            },
        }
    }
}

impl<'a, T> ListRef<'a, T>
where
    T: Element,
{
    //! Elements

    /// Gets the iterator of the elements.
    pub fn iter(&self) -> ListIter<'a, T> {
        ListIter::new(*self)
    }

    /// Checks if each element is before the next, in the order of their encodings.
    pub(crate) fn is_strictly_increasing(&self) -> bool {
        let len: usize = self.len();
        if len < 2 {
            return true;
        }
        let mut previous: T::Ref<'a> = unsafe { self.get_unchecked(0) };
        for index in 1..len {
            let element: T::Ref<'a> = unsafe { self.get_unchecked(index) };
            if T::cmp_refs(previous, element) != Ordering::Less {
                return false;
            }
            previous = element;
        }
        true
    }

    /// Searches the elements, which are in order, with the `compare` function.
    ///
    /// Gets the index of the element that is equal, or the index where it would be.
    ///
    /// # Note
    /// - The `compare` function compares an element of the list to the one to find.
    pub(crate) fn search<F>(&self, compare: F) -> Result<usize, usize>
    where
        F: Fn(T::Ref<'a>) -> Ordering,
    {
        let (mut low, mut high): (usize, usize) = (0, self.len());
        while low < high {
            let middle: usize = low + (high - low) / 2;
            match compare(unsafe { self.get_unchecked(middle) }) {
                Ordering::Less => low = middle + 1,
                Ordering::Greater => high = middle,
                Ordering::Equal => return Ok(middle),
            }
        }
        Err(low)
    }

    /// Decodes the list.
    ///
    /// # Note
    /// - Elements that are back to back are decoded together.
    /// - So the bytes of numbers and of structs of only numbers are copied.
    #[must_use]
    pub fn decode(&self) -> Vec<T> {
        match Self::PACKED_SIZE {
            Some(_) => unsafe { T::decode_elements_unchecked(self.bytes) },
            None => self.iter().map(T::decode_element).collect(),
        }
    }
}

impl<'a, T> IntoIterator for ListRef<'a, T>
where
    T: Element,
{
    type Item = T::Ref<'a>;
    type IntoIter = ListIter<'a, T>;

    fn into_iter(self) -> ListIter<'a, T> {
        self.iter()
    }
}

impl<T> Debug for ListRef<'_, T> {
    fn fmt(&self, f: &mut Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("ListRef")
            .field("bytes", &self.bytes)
            .finish()
    }
}
