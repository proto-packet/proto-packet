use crate::{
    Options, Reserved, TreeError, TypeName, TypeNameRef, TypeTag, VariantCase, WithCaseName,
    WithTypeName,
};
use std::num::NonZeroU16;

/// A variant.
///
/// # Contract
/// - No two cases have the same name.
/// - No two cases have the same tag number.
/// - No case has a reserved name or tag number.
#[must_use]
#[derive(Clone, Eq, PartialEq, Hash, Debug)]
pub struct Variant {
    pub(crate) comments: Vec<String>,
    pub(crate) options: Options,
    pub(crate) reserved: Reserved,
    pub(crate) type_name: TypeName,
    pub(crate) cases: Vec<VariantCase>,
}

impl Variant {
    //! Construction

    /// Creates a new [Variant].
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

impl Variant {
    //! Cases

    /// Gets the cases.
    pub fn cases(&self) -> &[VariantCase] {
        self.cases.as_slice()
    }

    /// Gets the case with the `name`.
    pub fn case_with_name(&self, name: &str) -> Option<&VariantCase> {
        self.cases.iter().find(|case| case.case_name() == name)
    }

    /// Gets the case with the `tag_number`.
    pub fn case_with_tag_number(&self, tag_number: NonZeroU16) -> Option<&VariantCase> {
        self.cases
            .iter()
            .find(|case| case.tag_number() == tag_number)
    }

    /// Gets the mutable type tags of the cases.
    pub fn type_tags_mut(&mut self) -> impl Iterator<Item = &mut TypeTag> {
        self.cases
            .iter_mut()
            .map(|case: &mut VariantCase| &mut case.type_tag)
    }

    /// Adds the `case`.
    pub fn add_case(&mut self, case: VariantCase) -> Result<(), TreeError> {
        self.can_add_case(&case)?;
        self.cases.push(case);
        Ok(())
    }

    /// Checks if the `case` can be added.
    fn can_add_case(&self, case: &VariantCase) -> Result<(), TreeError> {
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

impl WithTypeName for Variant {
    fn type_name(&self) -> TypeNameRef<'_> {
        self.type_name.to_ref()
    }
}
