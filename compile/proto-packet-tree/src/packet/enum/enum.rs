use crate::{
    Config, EnumCase, Reserved, TaggedMember, TreeError, TypeName, TypeNameRef, WithCaseName,
    WithTypeName,
};
use std::num::NonZeroU16;

/// An enum.
///
/// # Contract
/// - No two cases have the same name.
/// - No two cases have the same tag number.
/// - No case has a reserved name or tag number.
#[must_use]
#[derive(Clone, Eq, PartialEq, Hash, Debug)]
pub struct Enum {
    pub(crate) comments: Vec<String>,
    pub(crate) config: Config,
    pub(crate) is_deprecated: bool,
    pub(crate) reserved: Reserved,
    pub(crate) type_name: TypeName,
    pub(crate) cases: Vec<EnumCase>,
}

impl Enum {
    //! Construction

    /// Creates a new [Enum].
    pub fn new(type_name: TypeName) -> Self {
        Self {
            comments: Vec::default(),
            config: Config::default(),
            is_deprecated: false,
            reserved: Reserved::default(),
            type_name,
            cases: Vec::default(),
        }
    }
}

impl Enum {
    //! Cases

    /// Gets the cases.
    pub fn cases(&self) -> &[EnumCase] {
        self.cases.as_slice()
    }

    /// Gets the case with the `name`.
    #[must_use]
    pub fn case_with_name(&self, name: &str) -> Option<&EnumCase> {
        self.cases
            .iter()
            .find(|case: &&EnumCase| case.case_name() == name)
    }

    /// Gets the case with the `tag_number`.
    #[must_use]
    pub fn case_with_tag_number(&self, tag_number: NonZeroU16) -> Option<&EnumCase> {
        self.cases
            .iter()
            .find(|case: &&EnumCase| case.tag_number() == tag_number)
    }

    /// Adds the `case`.
    pub fn add_case(&mut self, case: EnumCase) -> Result<(), TreeError> {
        case.can_add_to(&self.type_name, &self.reserved, &self.cases)?;
        self.cases.push(case);
        Ok(())
    }
}

impl WithTypeName for Enum {
    fn type_name(&self) -> TypeNameRef<'_> {
        self.type_name.to_ref()
    }
}
