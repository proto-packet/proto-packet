use crate::{CaseName, CaseNameRef, Config, TaggedMember, TreeError, TypeName, WithCaseName};
use std::num::NonZeroU16;

/// A case of an enum.
#[must_use]
#[derive(Clone, Eq, PartialEq, Hash, Debug)]
pub struct EnumCase {
    pub(crate) comments: Vec<String>,
    pub(crate) config: Config,
    pub(crate) is_deprecated: bool,
    case_name: CaseName,
    tag_number: NonZeroU16,
}

impl EnumCase {
    //! Construction

    /// Creates a new [EnumCase].
    pub fn new(case_name: CaseName, tag_number: NonZeroU16) -> Self {
        Self {
            comments: Vec::default(),
            config: Config::default(),
            is_deprecated: false,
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

impl TaggedMember for EnumCase {
    fn member_name(&self) -> &str {
        self.case_name.value()
    }

    fn member_tag_number(&self) -> NonZeroU16 {
        self.tag_number
    }

    fn duplicate_name_error(&self, type_name: TypeName) -> TreeError {
        TreeError::DuplicateCaseName {
            type_name,
            case_name: self.case_name.clone(),
        }
    }
}
