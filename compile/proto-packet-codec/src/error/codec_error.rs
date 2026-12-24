use crate::Place;
use std::fmt::{Display, Formatter};

/// An error of a [Codec](crate::Codec).
#[must_use]
#[derive(Clone, Eq, PartialEq, Hash, Debug)]
pub struct CodecError {
    place: String,
    message: String,
}

impl CodecError {
    //! Construction

    /// Creates the [CodecError].
    pub(crate) fn new<M>(place: Place<'_>, message: M) -> Self
    where
        M: Display,
    {
        Self::at(place.to_string(), message.to_string())
    }

    /// Creates the [CodecError] at the text of a `place`.
    pub(crate) const fn at(place: String, message: String) -> Self {
        Self { place, message }
    }
}

impl CodecError {
    //! Properties

    /// Gets the place of the invalid value in the whole value. (ex: `cards[3].rank`)
    ///
    /// # Note
    /// - The place of the whole value is empty.
    /// - An entry of a map is at its index.
    #[must_use]
    pub fn place(&self) -> &str {
        self.place.as_str()
    }

    /// Gets the message.
    #[must_use]
    pub fn message(&self) -> &str {
        self.message.as_str()
    }
}

impl std::error::Error for CodecError {}

impl Display for CodecError {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        if !self.place.is_empty() {
            write!(f, "`{}`: ", self.place)?;
        }
        f.write_str(self.message.as_str())
    }
}
