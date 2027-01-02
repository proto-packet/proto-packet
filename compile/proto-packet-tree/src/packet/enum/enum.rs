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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{TagRange, WithReserved, case_name, tag, type_name};

    #[test]
    fn rejects_duplicate_and_reserved_cases() {
        let mut enumeration: Enum = Enum::new(type_name("Status"));
        let mut reserved: Reserved = Reserved::default();
        reserved
            .add_tag_range(TagRange::from(tag(9)))
            .expect("the tags are new");
        reserved
            .add_name("Removed".to_string())
            .expect("the name is new");
        enumeration
            .set_reserved(reserved.clone())
            .expect("no member is reserved");

        let ok: EnumCase = EnumCase::new(case_name("Ok"), tag(1));
        enumeration.add_case(ok.clone()).expect("the case is new");
        assert_eq!(enumeration.cases(), std::slice::from_ref(&ok));
        assert_eq!(enumeration.case_with_name("Ok"), Some(&ok));
        assert_eq!(enumeration.case_with_name("Missing"), None);
        assert_eq!(enumeration.case_with_tag_number(tag(1)), Some(&ok));
        assert_eq!(enumeration.case_with_tag_number(tag(2)), None);

        assert!(matches!(
            enumeration.add_case(EnumCase::new(case_name("Ok"), tag(2))),
            Err(TreeError::DuplicateCaseName { .. })
        ));
        assert!(matches!(
            enumeration.add_case(EnumCase::new(case_name("Err"), tag(1))),
            Err(TreeError::DuplicateTagNumber { .. })
        ));
        assert!(matches!(
            enumeration.add_case(EnumCase::new(case_name("Err"), tag(9))),
            Err(TreeError::ReservedTagNumber { .. })
        ));
        assert!(matches!(
            enumeration.add_case(EnumCase::new(case_name("Removed"), tag(2))),
            Err(TreeError::ReservedName { .. })
        ));

        let mut conflicting_tag: Reserved = Reserved::default();
        conflicting_tag
            .add_tag_range(TagRange::from(tag(1)))
            .expect("the tags are new");
        assert!(matches!(
            enumeration.set_reserved(conflicting_tag),
            Err(TreeError::ReservedTagNumber { .. })
        ));
        assert_eq!(enumeration.reserved(), &reserved);

        let mut conflicting_name: Reserved = Reserved::default();
        conflicting_name
            .add_name("Ok".to_string())
            .expect("the name is new");
        assert!(matches!(
            enumeration.set_reserved(conflicting_name),
            Err(TreeError::ReservedName { .. })
        ));
        assert_eq!(enumeration.reserved(), &reserved);
    }
}
