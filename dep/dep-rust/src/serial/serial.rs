use crate::serial::{ListVisitor, Ser};
use serde::ser::{SerializeSeq, SerializeTuple};
use serde::{Deserializer, Serializer};

/// A value with a serde form, which every type of a field, an element or a case has.
///
/// # Note
/// - A text format is human-readable. (ex: JSON or YAML)
/// - A binary format isn't. (ex: postcard)
/// - In a text format, a number that a parser could read as a float is text. (ex: a `u64`)
/// - So no reader loses its precision, and a reader takes it as text or as a number.
/// - A list or an array of bytes is base-64 text in a text format, and bytes in a binary one.
/// - A message is its encoded bytes in a binary format, which can't skip a field it doesn't know.
/// - So a reader of a newer message keeps the fields it doesn't know there too.
/// - An optional value is none or its value.
/// - An optional value of an optional type is a list of zero or one values.
/// - None can't tell the two absences of an optional type apart.
/// - The generated code implements this and serde's own traits for each generated type.
pub trait Serial: Sized {
    /// If a value can be the key of a map in a text format, as text or as an integer.
    const IS_TEXT_KEY: bool = false;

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

    /// Serializes the `values` of a list, or of an array when `is_array`, with the `serializer`.
    ///
    /// # Note
    /// - A list is a sequence of its values, and an array is a tuple of them.
    /// - A type overrides this when its values are written another way. (ex: bytes for `u8`)
    ///
    /// # Errors
    /// Returns the error of the `serializer`.
    fn serialize_values<S>(
        values: &[Self],
        is_array: bool,
        serializer: S,
    ) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        if is_array {
            let mut tuple: S::SerializeTuple = serializer.serialize_tuple(values.len())?;
            for value in values {
                tuple.serialize_element(&Ser::new(value))?;
            }
            tuple.end()
        } else {
            let mut seq: S::SerializeSeq = serializer.serialize_seq(Some(values.len()))?;
            for value in values {
                seq.serialize_element(&Ser::new(value))?;
            }
            seq.end()
        }
    }

    /// Deserializes the values of a list, or of an array of the `len`, with the `deserializer`.
    ///
    /// # Note
    /// - A type overrides this when its values are read another way. (ex: bytes for `u8`)
    /// - The length of an array is checked by the array.
    ///
    /// # Errors
    /// Returns an error if the input isn't the values.
    fn deserialize_values<'de, D>(
        deserializer: D,
        len: Option<usize>,
    ) -> Result<Vec<Self>, D::Error>
    where
        D: Deserializer<'de>,
    {
        let visitor: ListVisitor<Self> = ListVisitor::new(len);
        match len {
            Some(len) => deserializer.deserialize_tuple(len, visitor),
            None => deserializer.deserialize_seq(visitor),
        }
    }
}
