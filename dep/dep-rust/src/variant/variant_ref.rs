use crate::Error;
use crate::io::Element;
use crate::message::MessageRef;
use crate::support::{check_len, decode_u16_unchecked};
use alloc::boxed::Box;
use core::num::NonZeroU16;

/// An encoded variant, as the tag number of its case and the bytes of its value.
///
/// # Note
/// - A variant is the tag of its case and then the value, which is the rest of the variant.
/// - The types of the cases aren't known here, so the value is only its bytes.
/// - A value is stored like an element of a list, so a `bool` is a byte.
/// - A variant has one encoding, so two variants are equal when their bytes are.
#[must_use]
#[derive(Copy, Clone, Eq, PartialEq, Ord, PartialOrd, Hash, Debug)]
pub struct VariantRef<'a> {
    bytes: &'a [u8],
}

impl VariantRef<'_> {
    //! Layout

    /// The size of the tag, which is the size of a tag of a message.
    pub(crate) const TAG_SIZE: usize = MessageRef::TAG_SIZE;
}

impl VariantRef<'_> {
    //! Validation

    /// Validates the tag of the `bytes` of a variant.
    ///
    /// # Note
    /// - The value isn't validated, since its type isn't known here.
    ///
    /// # Errors
    /// Returns an error if the `bytes` are not a valid encoding.
    pub fn validate(bytes: &[u8]) -> Result<(), Error> {
        check_len(bytes, Self::TAG_SIZE)?;
        if unsafe { decode_u16_unchecked(bytes, 0) } == 0 {
            Err(Error::InvalidVariant)
        } else if bytes.len() > u32::MAX as usize {
            Err(Error::TooLarge)
        } else {
            Ok(())
        }
    }
}

impl<'a> VariantRef<'a> {
    //! Construction

    /// Creates a new ref with the `bytes`.
    ///
    /// # Errors
    /// Returns an error if the `bytes` are not a valid encoding.
    pub fn new(bytes: &'a [u8]) -> Result<Self, Error> {
        Self::validate(bytes)?;
        Ok(Self { bytes })
    }

    /// Creates a new ref with the `bytes`, without validating them.
    ///
    /// # Safety
    /// The `bytes` must be a valid encoding.
    pub const unsafe fn new_unchecked(bytes: &'a [u8]) -> Self {
        Self { bytes }
    }
}

impl<'a> VariantRef<'a> {
    //! Conversions

    /// Gets the encoded bytes.
    #[must_use]
    pub const fn as_bytes(&self) -> &'a [u8] {
        self.bytes
    }
}

impl AsRef<[u8]> for VariantRef<'_> {
    #[inline]
    fn as_ref(&self) -> &[u8] {
        self.bytes
    }
}

impl<'a> VariantRef<'a> {
    //! Case

    /// Gets the tag number of the case.
    #[inline]
    #[must_use]
    pub fn tag(&self) -> NonZeroU16 {
        unsafe { NonZeroU16::new_unchecked(decode_u16_unchecked(self.bytes, 0)) }
    }

    /// Gets the bytes of the value.
    #[inline]
    #[must_use]
    pub fn value(&self) -> &'a [u8] {
        unsafe { self.bytes.get_unchecked(Self::TAG_SIZE..) }
    }

    /// Validates the value as the type `T`.
    ///
    /// # Errors
    /// Returns an error if the value is not a valid `T`.
    #[inline]
    pub fn validate_value<T>(&self) -> Result<(), Error>
    where
        T: Element,
    {
        T::validate_element(self.value())
    }

    /// Validates the value as the value of a case without a value, which has no bytes.
    ///
    /// # Errors
    /// Returns an error if the value has any bytes.
    #[inline]
    pub fn validate_empty_value(&self) -> Result<(), Error> {
        match self.value().len() {
            0 => Ok(()),
            actual => Err(Error::TooLong {
                expected: 0,
                actual,
            }),
        }
    }

    /// Validates the value as the type `T`, with the `levels` that are left for it.
    ///
    /// # Errors
    /// Returns an error if the value is not a valid `T`, or if it needs more than the `levels`.
    #[inline]
    pub fn validate_value_nested<T>(&self, levels: usize) -> Result<(), Error>
    where
        T: Element,
    {
        T::validate_nested_element(self.value(), levels)
    }

    /// Reads the value as the type `T`.
    ///
    /// # Safety
    /// The value must be a valid `T`.
    #[inline]
    #[must_use]
    pub unsafe fn read_value_unchecked<T>(&self) -> T::Ref<'a>
    where
        T: Element,
    {
        unsafe { T::read_element_unchecked(self.value()) }
    }

    /// Reads the value as the type `T`, if the variant holds the case with the `tag`.
    ///
    /// # Safety
    /// The value must be a valid `T`, if the variant holds the case.
    #[inline]
    #[must_use]
    pub unsafe fn read_unchecked<T>(&self, tag: u16) -> Option<T::Ref<'a>>
    where
        T: Element,
    {
        if self.tag().get() == tag {
            Some(unsafe { self.read_value_unchecked::<T>() })
        } else {
            None
        }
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
        T::decode_element(unsafe { self.read_value_unchecked::<T>() })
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
        T::decode_element_boxed(unsafe { self.read_value_unchecked::<T>() })
    }
}
