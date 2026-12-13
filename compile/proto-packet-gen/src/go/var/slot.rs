/// The place of an optional value.
#[must_use]
#[derive(Clone, Eq, PartialEq, Hash, Debug)]
pub(crate) enum Slot {
    /// A `protopacket.Option` at the place.
    Option(String),

    /// A pointer at the place, which is nil when the value is absent.
    Pointer(String),
}

impl Slot {
    //! Expressions

    /// Gets the expression that is true when the value is present.
    pub(crate) fn present(&self) -> String {
        match self {
            Self::Option(place) => format!("{place}.Valid"),
            Self::Pointer(place) => format!("{place} != nil"),
        }
    }

    /// Gets the expression that is true when the value is absent.
    pub(crate) fn absent(&self) -> String {
        match self {
            Self::Option(place) => format!("!{place}.Valid"),
            Self::Pointer(place) => format!("{place} == nil"),
        }
    }

    /// Gets the place of the value, which is only there when it is present.
    pub(crate) fn value(&self) -> String {
        match self {
            Self::Option(place) => format!("{place}.Value"),
            Self::Pointer(place) => format!("(*{place})"),
        }
    }

    /// Gets the statement that marks the value present, before the value is set, if it needs one.
    ///
    /// # Note
    /// - A pointer gets a new value of the `go_type` of its value.
    pub(crate) fn before_set(&self, go_type: &str) -> Option<String> {
        match self {
            Self::Option(_) => None,
            Self::Pointer(place) => Some(format!("{place} = new({go_type})")),
        }
    }

    /// Gets the statement that marks the value present, after the value is set, if it needs one.
    pub(crate) fn after_set(&self) -> Option<String> {
        match self {
            Self::Option(place) => Some(format!("{place}.Valid = true")),
            Self::Pointer(_) => None,
        }
    }
}
