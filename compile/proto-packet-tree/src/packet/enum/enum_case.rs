use crate::{CaseName, CaseNameRef, Options, WithCaseName};
use std::num::NonZeroU16;

/// A case of an enum.
#[must_use]
#[derive(Clone, Eq, PartialEq, Hash, Debug)]
pub struct EnumCase {
    pub(crate) comments: Vec<String>,
    pub(crate) options: Options,
    case_name: CaseName,
    tag_number: NonZeroU16,
}

impl EnumCase {
    //! Construction

    /// Creates a new [EnumCase].
    pub fn new(case_name: CaseName, tag_number: NonZeroU16) -> Self {
        Self {
            comments: Vec::default(),
            options: Options::default(),
            case_name,
            tag_number,
        }
    }
}

impl EnumCase {
    //! Tag Number

    /// Gets the tag number.
    #[must_use]
    pub const fn tag_number(&self) -> NonZeroU16 {
        self.tag_number
    }
}

impl WithCaseName for EnumCase {
    fn case_name(&self) -> CaseNameRef<'_> {
        self.case_name.to_ref()
    }
}
