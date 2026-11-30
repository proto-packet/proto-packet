/// A config value.
#[must_use]
#[derive(Clone, Eq, PartialEq, Hash, Debug)]
pub enum ConfigValue {
    /// A boolean value. (ex: `true`)
    Bool(bool),

    /// A string value. (ex: `"Vec3"`)
    String(String),
}

impl ConfigValue {
    //! Properties

    /// Gets the `Bool` value.
    #[must_use]
    pub const fn as_bool(&self) -> Option<bool> {
        match self {
            Self::Bool(value) => Some(*value),
            Self::String(_) => None,
        }
    }

    /// Gets the `String` value.
    #[must_use]
    pub fn as_str(&self) -> Option<&str> {
        match self {
            Self::Bool(_) => None,
            Self::String(value) => Some(value.as_str()),
        }
    }
}
