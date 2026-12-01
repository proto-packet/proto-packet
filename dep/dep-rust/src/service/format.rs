/// The format of the request & the response of a call.
#[must_use]
#[derive(Copy, Clone, Ord, PartialOrd, Eq, PartialEq, Hash, Debug, Default)]
pub enum Format {
    /// The binary encoding.
    #[default]
    Binary,

    /// JSON, in the serde forms of the types. (see the `json` feature)
    Json,
}

impl Format {
    //! Names

    /// Gets the format with the `name`. (ex: `json`)
    #[must_use]
    pub fn from_name(name: &str) -> Option<Self> {
        match name {
            "binary" => Some(Self::Binary),
            "json" => Some(Self::Json),
            _ => None,
        }
    }

    /// Gets the name. (ex: `json`)
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Binary => "binary",
            Self::Json => "json",
        }
    }

    /// Gets the media type. (ex: `application/json`)
    #[must_use]
    pub const fn media_type(self) -> &'static str {
        match self {
            Self::Binary => "application/octet-stream",
            Self::Json => "application/json",
        }
    }
}
