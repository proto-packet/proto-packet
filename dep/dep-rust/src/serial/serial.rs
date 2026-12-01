use serde::{Deserializer, Serializer};

/// A value with a serde form, which every type of a field, an element or a case has.
///
/// # Note
/// - A text format is human-readable. (ex: JSON or YAML)
/// - A binary format isn't. (ex: postcard)
/// - In a text format, a number that a parser could read as a float is text. (ex: a `u64`)
/// - So no reader loses its precision, & a reader takes it as text or as a number.
/// - A list or an array of bytes is base-64 text in a text format, & bytes in a binary one.
/// - An optional value is none or its value.
/// - An optional value of an optional type is a list of zero or one values.
/// - None can't tell the two absences of an optional type apart.
/// - The generated code implements this & serde's own traits for each generated type.
pub trait Serial: Sized {
    /// If a value can be the key of a map in a text format, as text or as an integer.
    const IS_TEXT_KEY: bool = false;

    /// If the type is `u8`, so a list or an array of it is bytes.
    const IS_BYTE: bool = false;

    /// If the type is optional, so an optional value of it is a list of zero or one values.
    const IS_OPTIONAL: bool = false;

    /// Serializes the value with the `serializer`.
    ///
    /// # Errors
    /// Returns the error of the `serializer`.
    fn serialize_serial<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer;

    /// Deserializes a value with the `deserializer`.
    ///
    /// # Errors
    /// Returns an error if the input isn't a value of the type.
    fn deserialize_serial<'de, D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>;

    /// Deserializes a value into a `Box` with the `deserializer`.
    ///
    /// # Note
    /// - An array is read straight into its `Box`, so a large one can't overflow the stack.
    ///
    /// # Errors
    /// Returns an error if the input isn't a value of the type.
    fn deserialize_serial_boxed<'de, D>(deserializer: D) -> Result<Box<Self>, D::Error>
    where
        D: Deserializer<'de>,
    {
        Self::deserialize_serial(deserializer).map(Box::new)
    }

    /// Gets the byte of a value whose type `IS_BYTE`.
    #[must_use]
    fn serial_byte(&self) -> u8 {
        0
    }

    /// Gets the value of the `byte`, for a type that `IS_BYTE`.
    #[must_use]
    fn from_serial_byte(_byte: u8) -> Option<Self> {
        None
    }
}
