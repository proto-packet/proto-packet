use crate::c::{CType, CValue};

/// A value of a codec that can be absent, with the C code of its presence.
#[must_use]
#[derive(Clone, Debug)]
pub(crate) struct COptional {
    /// The C expression of whether the value is present.
    pub(crate) presence: String,

    /// The statement that marks the value as present, or `None` when reading it does.
    pub(crate) mark: Option<String>,

    /// The value.
    pub(crate) value: CValue,
}

impl COptional {
    //! Construction

    /// Creates the value of the member at the `place` of the `c_type`.
    ///
    /// # Note
    /// - A member that isn't an option is always present.
    /// - The pointer of a boxed option is `NULL` when it is absent.
    pub(crate) fn new(place: &str, c_type: &CType) -> Self {
        match c_type {
            CType::OptionBox(base) => Self {
                presence: format!("{place} != NULL"),
                mark: None,
                value: CValue::of_present_box(place.to_string(), base),
            },
            CType::Option(base) => Self {
                presence: format!("{place}.present"),
                mark: Some(format!("{place}.present = true;")),
                value: CValue::of_member(format!("{place}.value"), base),
            },
            _ => Self {
                presence: "true".to_string(),
                mark: None,
                value: CValue::of_member(place.to_string(), c_type),
            },
        }
    }
}
