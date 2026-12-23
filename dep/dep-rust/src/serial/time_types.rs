use crate::serial::{
    Serial, date_from_text, date_to_text, time_of_day_from_text, time_of_day_to_text,
};
use crate::types::{Date, Duration, Microtime, Millitime, Nanotime, TimeOfDay};
use serde::de::{Error, Unexpected, Visitor};
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use std::fmt::Formatter;

/// Implements [Serial] for each time type that is stored as an `i64`, which is the integer.
macro_rules! impl_serial_time {
    ($($type:ty),*) => {
        $(
            impl Serial for $type {
                const IS_TEXT_KEY: bool = true;

                fn serialize_serial<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
                where
                    S: Serializer,
                {
                    self.value().serialize_serial(serializer)
                }

                fn deserialize_serial<'de, D>(deserializer: D) -> Result<Self, D::Error>
                where
                    D: Deserializer<'de>,
                {
                    i64::deserialize_serial(deserializer).map(<$type>::new)
                }
            }
        )*
    };
}

impl_serial_time!(Nanotime, Microtime, Millitime, Duration);

/// A `date` is its ISO 8601 calendar date in a text format, and its days in a binary one.
impl Serial for Date {
    const IS_TEXT_KEY: bool = true;

    fn serialize_serial<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        if serializer.is_human_readable() {
            serializer.serialize_str(date_to_text(self.value()).as_str())
        } else {
            self.value().serialize(serializer)
        }
    }

    fn deserialize_serial<'de, D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        if deserializer.is_human_readable() {
            deserializer.deserialize_str(DateVisitor)
        } else {
            i32::deserialize(deserializer).map(Date::new)
        }
    }
}

/// The visitor of the text of a `date`.
#[must_use]
#[derive(Copy, Clone, Debug)]
struct DateVisitor;

impl<'de> Visitor<'de> for DateVisitor {
    type Value = Date;

    fn expecting(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        f.write_str("an ISO 8601 calendar date")
    }

    fn visit_str<E>(self, text: &str) -> Result<Self::Value, E>
    where
        E: Error,
    {
        date_from_text(text)
            .map(Date::new)
            .ok_or_else(|| E::invalid_value(Unexpected::Str(text), &self))
    }
}

/// A `timeofday` is its ISO 8601 time in a text format, and its nanoseconds in a binary one.
impl Serial for TimeOfDay {
    const IS_TEXT_KEY: bool = true;

    fn serialize_serial<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        if serializer.is_human_readable() {
            serializer.serialize_str(time_of_day_to_text(*self).as_str())
        } else {
            self.value().serialize(serializer)
        }
    }

    fn deserialize_serial<'de, D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        if deserializer.is_human_readable() {
            deserializer.deserialize_str(TimeOfDayVisitor)
        } else {
            let value: u64 = u64::deserialize(deserializer)?;
            TimeOfDay::new(value).ok_or_else(|| {
                D::Error::invalid_value(Unexpected::Unsigned(value), &"a time less than a day")
            })
        }
    }
}

/// The visitor of the text of a `timeofday`.
#[must_use]
#[derive(Copy, Clone, Debug)]
struct TimeOfDayVisitor;

impl<'de> Visitor<'de> for TimeOfDayVisitor {
    type Value = TimeOfDay;

    fn expecting(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        f.write_str("an ISO 8601 time of day")
    }

    fn visit_str<E>(self, text: &str) -> Result<Self::Value, E>
    where
        E: Error,
    {
        time_of_day_from_text(text).ok_or_else(|| E::invalid_value(Unexpected::Str(text), &self))
    }
}
