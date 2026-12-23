use crate::serial::{Level, Ser, Serial};
use serde::de::Visitor;
use serde::ser::{SerializeStruct, SerializeTuple};
use serde::{Deserializer, Serializer};

/// The serializer of the fields of a struct.
///
/// # Note
/// - In a text format, a struct is a map by field name. (ex: `{"x": 1, "y": 2}`)
/// - An absent optional field is left out of the map.
/// - In a binary format, a struct is a tuple of its fields, in the order they are declared.
#[must_use]
pub enum StructSerializer<S>
where
    S: Serializer,
{
    /// The fields of a text format.
    Text(S::SerializeStruct),

    /// The fields of a binary format.
    Binary(S::SerializeTuple),
}

impl<S> StructSerializer<S>
where
    S: Serializer,
{
    //! Construction

    /// Creates the [StructSerializer] of the struct with the `name` and the number of fields `len`.
    ///
    /// # Note
    /// - A text format leaves out the `absent` optional fields, so it writes `len - absent` fields.
    ///
    /// # Errors
    /// Returns the error of the `serializer`.
    pub fn new(
        serializer: S,
        name: &'static str,
        len: usize,
        absent: usize,
    ) -> Result<Self, S::Error> {
        debug_assert!(absent <= len);

        if serializer.is_human_readable() {
            serializer
                .serialize_struct(name, len.saturating_sub(absent))
                .map(Self::Text)
        } else {
            serializer.serialize_tuple(len).map(Self::Binary)
        }
    }
}

impl<S> StructSerializer<S>
where
    S: Serializer,
{
    //! Fields

    /// Serializes the field with the `name` and the `value`.
    ///
    /// # Errors
    /// Returns the error of the serializer.
    pub fn serialize_field<T>(&mut self, name: &'static str, value: &T) -> Result<(), S::Error>
    where
        T: Serial,
    {
        match self {
            Self::Text(fields) => fields.serialize_field(name, &Ser::new(value)),
            Self::Binary(fields) => fields.serialize_element(&Ser::new(value)),
        }
    }

    /// Serializes the optional field with the `name` and the `value`.
    ///
    /// # Note
    /// - In a text format, an absent field is left out, and a present one is its value.
    ///
    /// # Errors
    /// Returns the error of the serializer.
    pub fn serialize_optional_field<T>(
        &mut self,
        name: &'static str,
        value: &Option<T>,
    ) -> Result<(), S::Error>
    where
        T: Serial,
    {
        match (self, value) {
            (Self::Text(fields), Some(value)) => fields.serialize_field(name, &Ser::new(value)),
            (Self::Text(fields), None) => fields.skip_field(name),
            (Self::Binary(fields), value) => fields.serialize_element(&Ser::new(value)),
        }
    }

    /// Ends the struct.
    ///
    /// # Errors
    /// Returns the error of the serializer.
    pub fn end(self) -> Result<S::Ok, S::Error> {
        match self {
            Self::Text(fields) => fields.end(),
            Self::Binary(fields) => fields.end(),
        }
    }
}

/// Deserializes a struct with the `name` and the `fields` names, with the `visitor`.
///
/// # Note
/// - In a text format, the `visitor` visits a map.
/// - A text format may also give the fields as a list, in declared order. (ex: `[1, 2]`)
/// - In a binary format, it visits a sequence of the fields in the order they are declared.
/// - A struct is a level, so it is an error past the most levels.
///
/// # Errors
/// Returns an error if the input isn't a struct, or if it has too many levels.
pub fn deserialize_struct<'de, V, D>(
    deserializer: D,
    name: &'static str,
    fields: &'static [&'static str],
    visitor: V,
) -> Result<V::Value, D::Error>
where
    V: Visitor<'de>,
    D: Deserializer<'de>,
{
    let _level: Level = Level::enter()?;
    if deserializer.is_human_readable() {
        deserializer.deserialize_struct(name, fields, visitor)
    } else {
        deserializer.deserialize_tuple(fields.len(), visitor)
    }
}
