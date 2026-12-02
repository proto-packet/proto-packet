/// What back-to-back values of a plain type are checked for.
#[must_use]
#[derive(Copy, Clone, Eq, PartialEq, Hash, Debug)]
pub(crate) enum PlainCheck {
    /// Every value is valid, so nothing is checked.
    None,

    /// The values are only `f32` values.
    Float32,

    /// The values are only `f64` values.
    Float64,

    /// The values are only `char` values.
    Char,

    /// The values are only `timeofday` values.
    TimeOfDay,

    /// The values have more than one of the checks, so each one is checked on its own.
    Mixed,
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
