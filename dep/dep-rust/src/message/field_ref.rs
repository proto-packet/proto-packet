use crate::Error;
use crate::io::Element;
use alloc::boxed::Box;

/// A field of an encoded message, as its tag number and the bytes of its value.
///
/// # Note
/// - A value is stored like an element of a list, so a `bool` is a byte.
#[must_use]
#[derive(Copy, Clone, Eq, PartialEq, Hash, Debug)]
pub struct FieldRef<'a> {
    tag: u16,
    value: &'a [u8],
}

impl<'a> FieldRef<'a> {
    //! Construction

    /// Creates a new field with the `tag` and the bytes of its `value`.
    pub const fn new(tag: u16, value: &'a [u8]) -> Self {
        Self { tag, value }
    }
}

impl<'a> FieldRef<'a> {
    //! Properties

    /// Gets the tag number.
    #[must_use]
    pub const fn tag(&self) -> u16 {
        self.tag
    }

    /// Gets the bytes of the value.
    #[must_use]
    pub const fn value(&self) -> &'a [u8] {
        self.value
    }
}

impl<'a> FieldRef<'a> {
    //! Value

    /// Validates the value as the type `T`.
    ///
    /// # Errors
    /// Returns an error if the value is not a valid `T`.
    #[inline]
    pub fn validate_value<T>(&self) -> Result<(), Error>
    where
        T: Element,
    {
        T::validate_element(self.value)
    }

    /// Validates the value as the type `T`, with the `levels` that are left for it.
    ///
    /// # Errors
    /// - The value is not a valid `T`.
    /// - The value needs more than the `levels`.
    #[inline]
    pub fn validate_value_nested<T>(&self, levels: usize) -> Result<(), Error>
    where
        T: Element,
    {
        T::validate_nested_element(self.value, levels)
    }

    /// Reads the value as the type `T`.
    ///
    /// # Safety
    /// The value must be a valid `T`.
    #[inline]
    #[must_use]
    pub unsafe fn read_unchecked<T>(&self) -> T::Ref<'a>
    where
        T: Element,
    {
        unsafe { T::read_element_unchecked(self.value) }
    }

    /// Decodes the value as the type `T`.
    ///
    /// # Safety
    /// The value must be a valid `T`.
    #[inline]
    #[must_use]
    pub unsafe fn decode_unchecked<T>(&self) -> T
    where
        T: Element,
    {
        T::decode_element(unsafe { self.read_unchecked::<T>() })
    }

    /// Decodes the value as the type `T` into a `Box`.
    ///
    /// # Safety
    /// The value must be a valid `T`.
    #[inline]
    #[must_use]
    pub unsafe fn decode_boxed_unchecked<T>(&self) -> Box<T>
    where
        T: Element,
    {
        T::decode_element_boxed(unsafe { self.read_unchecked::<T>() })
    }
}
