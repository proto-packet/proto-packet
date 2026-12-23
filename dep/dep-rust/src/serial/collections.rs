use crate::serial::{De, Ser, Serial};
use serde::de::{Error, Expected, IgnoredAny, MapAccess, SeqAccess, Visitor};
use serde::ser::{SerializeMap, SerializeSeq};
use serde::{Deserializer, Serializer};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Formatter;
use std::marker::PhantomData;

/// A list is a sequence of its elements, or bytes when its elements are bytes.
impl<T> Serial for Vec<T>
where
    T: Serial,
{
    fn serialize_serial<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        T::serialize_values(self.as_slice(), false, serializer)
    }

    fn deserialize_serial<'de, D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        T::deserialize_values(deserializer, None)
    }
}

/// The expected length of an array.
#[must_use]
#[derive(Copy, Clone, Debug)]
pub(crate) struct ArrayLen {
    len: usize,
}

impl ArrayLen {
    //! Construction

    /// Creates the [ArrayLen].
    pub(crate) const fn new(len: usize) -> Self {
        Self { len }
    }
}

impl Expected for ArrayLen {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        write!(f, "an array of length {}", self.len)
    }
}

/// The visitor of a list.
#[must_use]
#[derive(Copy, Clone, Debug)]
pub(crate) struct ListVisitor<T> {
    max_len: Option<usize>,
    marker: PhantomData<T>,
}

impl<T> ListVisitor<T> {
    //! Construction

    /// Creates a visitor with an optional `max_len` bound.
    pub(crate) const fn new(max_len: Option<usize>) -> Self {
        Self {
            max_len,
            marker: PhantomData,
        }
    }
}

impl<'de, T> Visitor<'de> for ListVisitor<T>
where
    T: Serial,
{
    type Value = Vec<T>;

    fn expecting(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        match self.max_len {
            Some(max) => ArrayLen::new(max).fmt(f),
            None => f.write_str("a list"),
        }
    }

    fn visit_seq<A>(self, mut seq: A) -> Result<Self::Value, A::Error>
    where
        A: SeqAccess<'de>,
    {
        match self.max_len {
            Some(max) => {
                let cap: usize = seq.size_hint().unwrap_or(0).min(max).min(4096);
                let mut elements: Vec<T> = Vec::with_capacity(cap);
                while elements.len() < max {
                    let Some(element) = seq.next_element::<De<T>>()? else {
                        return Ok(elements);
                    };
                    elements.push(element.into_value());
                }
                if seq.next_element::<IgnoredAny>()?.is_some() {
                    return Err(A::Error::invalid_length(max + 1, &ArrayLen::new(max)));
                }
                Ok(elements)
            }
            None => {
                let mut elements: Vec<T> =
                    Vec::with_capacity(seq.size_hint().unwrap_or(0).min(4096));
                while let Some(element) = seq.next_element::<De<T>>()? {
                    elements.push(element.into_value());
                }
                Ok(elements)
            }
        }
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
        T::serialize_values(self.as_slice(), true, serializer)
    }

    fn deserialize_serial<'de, D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        let elements: Vec<T> = T::deserialize_values(deserializer, Some(N))?;
        let len: usize = elements.len();
        <[T; N]>::try_from(elements).map_err(|_| D::Error::invalid_length(len, &ArrayLen::new(N)))
    }

    fn deserialize_serial_boxed<'de, D>(deserializer: D) -> Result<Box<Self>, D::Error>
    where
        D: Deserializer<'de>,
    {
        let elements: Vec<T> = T::deserialize_values(deserializer, Some(N))?;
        let len: usize = elements.len();
        Box::<[T; N]>::try_from(elements)
            .map_err(|_| D::Error::invalid_length(len, &ArrayLen::new(N)))
    }
}

/// A map is a map of its entries.
///
/// # Note
/// - In a text format, a map whose key isn't text or an integer is a list of its entries.
/// - Each entry is a key and then its value.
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
        let Some(value) = seq.next_element::<De<T>>()? else {
            return Ok(None);
        };
        if seq.next_element::<IgnoredAny>()?.is_some() {
            return Err(A::Error::invalid_length(2, &"zero or one values"));
        }
        Ok(Some(value.into_value()))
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
