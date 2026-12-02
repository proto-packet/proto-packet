use crate::serial::{Bytes, De, Ser, Serial, serialize_bytes};
use serde::de::{Error, IgnoredAny, MapAccess, SeqAccess, Visitor};
use serde::ser::{SerializeMap, SerializeSeq, SerializeTuple};
use serde::{Deserialize, Deserializer, Serializer};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Formatter;
use std::marker::PhantomData;

/// Serializes the bytes of the `elements`, which are of a type that `IS_BYTE`.
fn serialize_element_bytes<T, S>(elements: &[T], serializer: S) -> Result<S::Ok, S::Error>
where
    T: Serial,
    S: Serializer,
{
    let bytes: Vec<u8> = elements.iter().map(T::serial_byte).collect();
    serialize_bytes(bytes.as_slice(), serializer)
}

/// Gets the elements of the `bytes`, of a type that `IS_BYTE`.
fn element_bytes<T, E>(bytes: Vec<u8>) -> Result<Vec<T>, E>
where
    T: Serial,
    E: Error,
{
    bytes
        .into_iter()
        .map(|byte: u8| T::from_serial_byte(byte).ok_or_else(|| E::custom("not a byte")))
        .collect()
}

/// A list is a sequence of its elements, or bytes when its elements are bytes.
impl<T> Serial for Vec<T>
where
    T: Serial,
{
    fn serialize_serial<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        if T::IS_BYTE {
            return serialize_element_bytes(self.as_slice(), serializer);
        }
        let mut seq: S::SerializeSeq = serializer.serialize_seq(Some(self.len()))?;
        for element in self {
            seq.serialize_element(&Ser::new(element))?;
        }
        seq.end()
    }

    fn deserialize_serial<'de, D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        if T::IS_BYTE {
            return element_bytes(Bytes::deserialize(deserializer)?.into_vec());
        }
        deserializer.deserialize_seq(ListVisitor::<T> {
            marker: PhantomData,
        })
    }
}

/// The visitor of a list.
#[must_use]
#[derive(Copy, Clone, Debug)]
struct ListVisitor<T> {
    marker: PhantomData<T>,
}

impl<'de, T> Visitor<'de> for ListVisitor<T>
where
    T: Serial,
{
    type Value = Vec<T>;

    fn expecting(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        f.write_str("a list")
    }

    fn visit_seq<A>(self, mut seq: A) -> Result<Self::Value, A::Error>
    where
        A: SeqAccess<'de>,
    {
        let mut elements: Vec<T> = Vec::with_capacity(seq.size_hint().unwrap_or(0).min(4096));
        while let Some(element) = seq.next_element::<De<T>>()? {
            elements.push(element.into_value());
        }
        Ok(elements)
    }
}

/// An array is a tuple of its elements, or bytes when its elements are bytes.
impl<T, const N: usize> Serial for [T; N]
where
    T: Serial,
{
    fn serialize_serial<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        if T::IS_BYTE {
            return serialize_element_bytes(self.as_slice(), serializer);
        }
        let mut tuple: S::SerializeTuple = serializer.serialize_tuple(N)?;
        for element in self {
            tuple.serialize_element(&Ser::new(element))?;
        }
        tuple.end()
    }

    fn deserialize_serial<'de, D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        let elements: Vec<T> = array_elements::<T, D, N>(deserializer)?;
        let len: usize = elements.len();
        <[T; N]>::try_from(elements).map_err(|_| D::Error::invalid_length(len, &"the array length"))
    }

    fn deserialize_serial_boxed<'de, D>(deserializer: D) -> Result<Box<Self>, D::Error>
    where
        D: Deserializer<'de>,
    {
        let elements: Vec<T> = array_elements::<T, D, N>(deserializer)?;
        let len: usize = elements.len();
        Box::<[T; N]>::try_from(elements)
            .map_err(|_| D::Error::invalid_length(len, &"the array length"))
    }
}

/// Deserializes the elements of an array of the length `N` with the `deserializer`.
///
/// # Errors
/// Returns an error if the input isn't a sequence of elements, or bytes for an array of bytes.
fn array_elements<'de, T, D, const N: usize>(deserializer: D) -> Result<Vec<T>, D::Error>
where
    T: Serial,
    D: Deserializer<'de>,
{
    if T::IS_BYTE {
        element_bytes(Bytes::deserialize(deserializer)?.into_vec())
    } else {
        deserializer.deserialize_tuple(
            N,
            ListVisitor::<T> {
                marker: PhantomData,
            },
        )
    }
}

/// A map is a map of its entries.
///
/// # Note
/// - In a text format, a map whose key isn't text or an integer is a list of its entries.
/// - Each entry is a key & then its value.
impl<K, V> Serial for BTreeMap<K, V>
where
    K: Serial + Ord,
    V: Serial,
{
    fn serialize_serial<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        if serializer.is_human_readable() && !K::IS_TEXT_KEY {
            let mut seq: S::SerializeSeq = serializer.serialize_seq(Some(self.len()))?;
            for (key, value) in self {
                seq.serialize_element(&(Ser::new(key), Ser::new(value)))?;
            }
            return seq.end();
        }
        let mut map: S::SerializeMap = serializer.serialize_map(Some(self.len()))?;
        for (key, value) in self {
            map.serialize_entry(&Ser::new(key), &Ser::new(value))?;
        }
        map.end()
    }

    fn deserialize_serial<'de, D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        let visitor: MapVisitor<K, V> = MapVisitor {
            marker: PhantomData,
        };
        if deserializer.is_human_readable() && !K::IS_TEXT_KEY {
            deserializer.deserialize_seq(visitor)
        } else {
            deserializer.deserialize_map(visitor)
        }
    }
}

/// The visitor of a map, as a map or as a sequence of its entries.
#[must_use]
#[derive(Copy, Clone, Debug)]
struct MapVisitor<K, V> {
    marker: PhantomData<(K, V)>,
}

impl<'de, K, V> Visitor<'de> for MapVisitor<K, V>
where
    K: Serial + Ord,
    V: Serial,
{
    type Value = BTreeMap<K, V>;

    fn expecting(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        f.write_str("a map")
    }

    fn visit_map<A>(self, mut access: A) -> Result<Self::Value, A::Error>
    where
        A: MapAccess<'de>,
    {
        let mut map: BTreeMap<K, V> = BTreeMap::default();
        while let Some((key, value)) = access.next_entry::<De<K>, De<V>>()? {
            if map.insert(key.into_value(), value.into_value()).is_some() {
                return Err(A::Error::custom("a repeated key"));
            }
        }
        Ok(map)
    }

    fn visit_seq<A>(self, mut seq: A) -> Result<Self::Value, A::Error>
    where
        A: SeqAccess<'de>,
    {
        let mut map: BTreeMap<K, V> = BTreeMap::default();
        while let Some((key, value)) = seq.next_element::<(De<K>, De<V>)>()? {
            if map.insert(key.into_value(), value.into_value()).is_some() {
                return Err(A::Error::custom("a repeated key"));
            }
        }
        Ok(map)
    }
}

/// A set is a sequence of its elements, in their order.
impl<T> Serial for BTreeSet<T>
where
    T: Serial + Ord,
{
    fn serialize_serial<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        let mut seq: S::SerializeSeq = serializer.serialize_seq(Some(self.len()))?;
        for element in self {
            seq.serialize_element(&Ser::new(element))?;
        }
        seq.end()
    }

    fn deserialize_serial<'de, D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        deserializer.deserialize_seq(SetVisitor::<T> {
            marker: PhantomData,
        })
    }
}

/// The visitor of a set.
#[must_use]
#[derive(Copy, Clone, Debug)]
struct SetVisitor<T> {
    marker: PhantomData<T>,
}

impl<'de, T> Visitor<'de> for SetVisitor<T>
where
    T: Serial + Ord,
{
    type Value = BTreeSet<T>;

    fn expecting(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        f.write_str("a set")
    }

    fn visit_seq<A>(self, mut seq: A) -> Result<Self::Value, A::Error>
    where
        A: SeqAccess<'de>,
    {
        let mut set: BTreeSet<T> = BTreeSet::default();
        while let Some(element) = seq.next_element::<De<T>>()? {
            if !set.insert(element.into_value()) {
                return Err(A::Error::custom("a repeated element"));
            }
        }
        Ok(set)
    }
}

/// An optional value is none or its value.
///
/// # Note
/// - When its type is optional, it is a list of zero or one values.
impl<T> Serial for Option<T>
where
    T: Serial,
{
    const IS_OPTIONAL: bool = true;

    fn serialize_serial<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        if T::IS_OPTIONAL {
            let mut seq: S::SerializeSeq =
                serializer.serialize_seq(Some(usize::from(self.is_some())))?;
            if let Some(value) = self {
                seq.serialize_element(&Ser::new(value))?;
            }
            return seq.end();
        }
        match self {
            Some(value) => serializer.serialize_some(&Ser::new(value)),
            None => serializer.serialize_none(),
        }
    }

    fn deserialize_serial<'de, D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        let visitor: OptionVisitor<T> = OptionVisitor {
            marker: PhantomData,
        };
        if T::IS_OPTIONAL {
            deserializer.deserialize_seq(visitor)
        } else {
            deserializer.deserialize_option(visitor)
        }
    }
}

/// The visitor of an optional value, as none or its value, or as a list of zero or one values.
#[must_use]
#[derive(Copy, Clone, Debug)]
struct OptionVisitor<T> {
    marker: PhantomData<T>,
}

impl<'de, T> Visitor<'de> for OptionVisitor<T>
where
    T: Serial,
{
    type Value = Option<T>;

    fn expecting(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        f.write_str("an optional value")
    }

    fn visit_none<E>(self) -> Result<Self::Value, E>
    where
        E: Error,
    {
        Ok(None)
    }

    fn visit_unit<E>(self) -> Result<Self::Value, E>
    where
        E: Error,
    {
        Ok(None)
    }

    fn visit_some<D>(self, deserializer: D) -> Result<Self::Value, D::Error>
    where
        D: Deserializer<'de>,
    {
        T::deserialize_serial(deserializer).map(Some)
    }

    fn visit_seq<A>(self, mut seq: A) -> Result<Self::Value, A::Error>
    where
        A: SeqAccess<'de>,
    {
        let value: Option<T> = seq.next_element::<De<T>>()?.map(De::into_value);
        if seq.next_element::<IgnoredAny>()?.is_some() {
            return Err(A::Error::invalid_length(2, &"zero or one values"));
        }
        Ok(value)
    }
}

/// A boxed value is its value.
impl<T> Serial for Box<T>
where
    T: Serial,
{
    const IS_TEXT_KEY: bool = T::IS_TEXT_KEY;

    const IS_OPTIONAL: bool = T::IS_OPTIONAL;

    fn serialize_serial<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        T::serialize_serial(self, serializer)
    }

    fn deserialize_serial<'de, D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        T::deserialize_serial_boxed(deserializer)
    }
}
