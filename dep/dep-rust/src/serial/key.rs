use serde::de::{Error, Visitor};
use serde::{Deserialize, Deserializer};
use std::borrow::Cow;
use std::fmt::Formatter;

/// The key of a field or a case, which is its name or the text of its tag number.
///
/// # Note
/// - A key is borrowed from the input when the format can.
#[must_use]
#[derive(Clone, Ord, PartialOrd, Eq, PartialEq, Hash, Debug)]
pub struct Key<'de> {
    text: Cow<'de, str>,
}

impl Key<'_> {
    //! Properties

    /// Gets the text.
    #[must_use]
    pub fn as_str(&self) -> &str {
        self.text.as_ref()
    }
}

impl<'de> Deserialize<'de> for Key<'de> {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        deserializer.deserialize_str(KeyVisitor)
    }
}

/// The visitor of a [Key].
#[must_use]
#[derive(Copy, Clone, Debug)]
struct KeyVisitor;

impl<'de> Visitor<'de> for KeyVisitor {
    type Value = Key<'de>;

    fn expecting(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        f.write_str("a name or a tag number")
    }

    fn visit_borrowed_str<E>(self, text: &'de str) -> Result<Self::Value, E>
    where
        E: Error,
    {
        Ok(Key {
            text: Cow::Borrowed(text),
        })
    }

    fn visit_str<E>(self, text: &str) -> Result<Self::Value, E>
    where
        E: Error,
    {
        Ok(Key {
            text: Cow::Owned(text.to_string()),
        })
    }

    fn visit_string<E>(self, text: String) -> Result<Self::Value, E>
    where
        E: Error,
    {
        Ok(Key {
            text: Cow::Owned(text),
        })
    }

    fn visit_u64<E>(self, value: u64) -> Result<Self::Value, E>
    where
        E: Error,
    {
        Ok(Key {
            text: Cow::Owned(value.to_string()),
        })
    }
}
