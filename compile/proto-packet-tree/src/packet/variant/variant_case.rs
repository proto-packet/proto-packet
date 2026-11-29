use crate::{CaseName, CaseNameRef, Options, TypeTag, WithCaseName};
use std::num::NonZeroU16;

/// A case of a variant.
#[must_use]
#[derive(Clone, Eq, PartialEq, Hash, Debug)]
pub struct VariantCase {
    pub(crate) comments: Vec<String>,
    pub(crate) options: Options,
    case_name: CaseName,
    pub(crate) type_tag: TypeTag,
    pub(crate) is_boxed: bool,
    tag_number: NonZeroU16,
}

impl VariantCase {
    //! Construction

    /// Creates a new [VariantCase].
    pub fn new(case_name: CaseName, type_tag: TypeTag, tag_number: NonZeroU16) -> Self {
        Self {
            comments: Vec::default(),
            options: Options::default(),
            case_name,
            type_tag,
            is_boxed: false,
            tag_number,
        }
    }
}

impl VariantCase {
    //! Tag Number

    /// Gets the tag number.
    #[must_use]
    pub const fn tag_number(&self) -> NonZeroU16 {
        self.tag_number
    }
}

impl WithCaseName for VariantCase {
    fn case_name(&self) -> CaseNameRef<'_> {
        self.case_name.to_ref()
    }
}
