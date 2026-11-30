use crate::serial::Serial;
use serde::{Deserialize, Deserializer, Serialize, Serializer};

/// A borrowed value that serde serializes in its [Serial] form.
#[must_use]
#[derive(Copy, Clone, Debug)]
pub(crate) struct Ser<'a, T> {
    value: &'a T,
}

impl<'a, T> Ser<'a, T> {
    //! Construction

    /// Creates the [Ser] of the `value`.
    pub(crate) const fn new(value: &'a T) -> Self {
        Self { value }
    }
}

impl<T> Serialize for Ser<'_, T>
where
    T: Serial,
{
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        self.value.serialize_serial(serializer)
    }
}

/// A value that serde deserializes from its [Serial] form.
#[must_use]
#[derive(Copy, Clone, Debug)]
pub(crate) struct De<T> {
    value: T,
}

impl<T> De<T> {
    //! Conversions

    /// Converts the [De] to its value.
    pub(crate) fn into_value(self) -> T {
        self.value
    }
}

impl<'de, T> Deserialize<'de> for De<T>
where
    T: Serial,
{
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        T::deserialize_serial(deserializer).map(|value: T| Self { value })
    }
}
