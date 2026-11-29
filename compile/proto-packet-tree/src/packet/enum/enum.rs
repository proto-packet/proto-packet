use crate::{
    EnumCase, Options, Reserved, TreeError, TypeName, TypeNameRef, WithCaseName, WithTypeName,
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
    pub(crate) options: Options,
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
            options: Options::default(),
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
    pub fn case_with_name(&self, name: &str) -> Option<&EnumCase> {
        self.cases.iter().find(|case| case.case_name() == name)
    }

    /// Gets the case with the `tag_number`.
    pub fn case_with_tag_number(&self, tag_number: NonZeroU16) -> Option<&EnumCase> {
        self.cases
            .iter()
            .find(|case| case.tag_number() == tag_number)
    }

    /// Adds the `case`.
    pub fn add_case(&mut self, case: EnumCase) -> Result<(), TreeError> {
        self.can_add_case(&case)?;
        self.cases.push(case);
        Ok(())
    }

    /// Checks if the `case` can be added.
    fn can_add_case(&self, case: &EnumCase) -> Result<(), TreeError> {
        if self.case_with_name(&case.case_name()).is_some() {
            return Err(TreeError::DuplicateCaseName {
                type_name: self.type_name.clone(),
                case_name: case.case_name().into_owned(),
            });
        }
        if self.case_with_tag_number(case.tag_number()).is_some() {
            return Err(TreeError::DuplicateTagNumber {
                type_name: self.type_name.clone(),
                tag_number: case.tag_number(),
            });
        }
        self.reserved
            .allows_member(&self.type_name, case.tag_number(), &case.case_name())
    }
}

impl WithTypeName for Enum {
    fn type_name(&self) -> TypeNameRef<'_> {
        self.type_name.to_ref()
    }
}
