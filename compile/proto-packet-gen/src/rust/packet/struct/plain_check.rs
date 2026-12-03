use crate::rust::ValueCheck;

/// What back-to-back values of a plain type are checked for.
#[must_use]
#[derive(Copy, Clone, Eq, PartialEq, Hash, Debug)]
pub(crate) enum PlainCheck {
    /// Every value is valid, so nothing is checked.
    None,

    /// The values are all of one checked value type.
    Value(ValueCheck),

    /// The values have more than one of the checks, so each one is checked on its own.
    Mixed,
}

impl From<Option<ValueCheck>> for PlainCheck {
    fn from(check: Option<ValueCheck>) -> Self {
        check.map_or(Self::None, Self::Value)
    }
}

impl PlainCheck {
    //! Properties

    /// Gets the check of values of this check next to values of the `other` check.
    ///
    /// # Note
    /// - Values that are always valid can't be checked like the values next to them.
    /// - Only two of the same check merge into that check.
    pub(crate) fn merge(self, other: Self) -> Self {
        if self == other { self } else { Self::Mixed }
    }
}
