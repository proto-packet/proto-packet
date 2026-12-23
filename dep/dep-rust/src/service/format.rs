/// The format of the request and the response of a call.
#[must_use]
#[non_exhaustive]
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

    /// Gets the format with the `media_type`. (ex: `application/json; charset=utf-8`)
    ///
    /// # Note
    /// - The parameters of the media type are ignored, and so is its case.
    #[must_use]
    pub fn from_media_type(media_type: &str) -> Option<Self> {
        let essence: &str = media_type.split(';').next().unwrap_or_default().trim();
        [Self::Binary, Self::Json]
            .into_iter()
            .find(|format: &Self| format.media_type().eq_ignore_ascii_case(essence))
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
