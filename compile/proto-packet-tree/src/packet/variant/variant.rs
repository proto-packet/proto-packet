use crate::{
    Config, Reserved, TaggedMember, TreeError, TypeName, TypeNameRef, TypeTag, VariantCase,
    WithCaseName, WithTypeName,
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
    pub(crate) config: Config,
    pub(crate) is_deprecated: bool,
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
            config: Config::default(),
            is_deprecated: false,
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
    #[must_use]
    pub fn case_with_name(&self, name: &str) -> Option<&VariantCase> {
        self.cases
            .iter()
            .find(|case: &&VariantCase| case.case_name() == name)
    }

    /// Gets the case with the `tag_number`.
    #[must_use]
    pub fn case_with_tag_number(&self, tag_number: NonZeroU16) -> Option<&VariantCase> {
        self.cases
            .iter()
            .find(|case: &&VariantCase| case.tag_number() == tag_number)
    }

    /// Adds the `case`.
    pub fn add_case(&mut self, case: VariantCase) -> Result<(), TreeError> {
        case.can_add_to(&self.type_name, &self.reserved, &self.cases)?;
        self.cases.push(case);
        Ok(())
    }

    /// Maps the type tag of each case with the `map` function.
    ///
    /// # Note
    /// - The `map` function gets the name of the type, the name of the case and its type tag.
    /// - A case without a value has no type tag to map.
    ///
    /// # Errors
    /// Returns the first error of the `map` function. The cases before it stay mapped.
    pub(crate) fn try_map_type_tags<E, F>(&mut self, mut map: F) -> Result<(), E>
    where
        F: FnMut(TypeNameRef<'_>, &str, &TypeTag) -> Result<TypeTag, E>,
    {
        for case in &mut self.cases {
            if let Some(type_tag) = case.type_tag() {
                let type_tag: TypeTag = map(self.type_name.to_ref(), &case.case_name(), type_tag)?;
                case.set_value_type_tag(type_tag);
            }
        }
        Ok(())
    }
}

impl WithTypeName for Variant {
    fn type_name(&self) -> TypeNameRef<'_> {
        self.type_name.to_ref()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{GeneralType, TagRange, WithReserved, case_name, tag, type_name};

    #[test]
    fn rejects_duplicate_and_reserved_cases() {
        let mut variant: Variant = Variant::new(type_name("Value"));
        let mut reserved: Reserved = Reserved::default();
        reserved
            .add_tag_range(TagRange::from(tag(7)))
            .expect("the tags are new");
        reserved
            .add_name("Old".to_string())
            .expect("the name is new");
        variant
            .set_reserved(reserved.clone())
            .expect("no member is reserved");

        let empty: VariantCase = VariantCase::new(case_name("Empty"), None, tag(1));
        let text: VariantCase = VariantCase::new_boxed(
            case_name("Text"),
            TypeTag::from(GeneralType::String),
            tag(2),
        );
        variant.add_case(empty.clone()).expect("the case is new");
        variant.add_case(text.clone()).expect("the case is new");

        assert_eq!(variant.cases(), &[empty, text.clone()]);
        assert_eq!(variant.case_with_name("Text"), Some(&text));
        assert_eq!(variant.case_with_tag_number(tag(2)), Some(&text));
        assert_eq!(variant.case_with_tag_number(tag(3)), None);

        assert!(matches!(
            variant.add_case(VariantCase::new(case_name("Empty"), None, tag(3))),
            Err(TreeError::DuplicateCaseName { .. })
        ));
        assert!(matches!(
            variant.add_case(VariantCase::new(case_name("Other"), None, tag(1))),
            Err(TreeError::DuplicateTagNumber { .. })
        ));
        assert!(matches!(
            variant.add_case(VariantCase::new(case_name("Other"), None, tag(7))),
            Err(TreeError::ReservedTagNumber { .. })
        ));
        assert!(matches!(
            variant.add_case(VariantCase::new(case_name("Old"), None, tag(3))),
            Err(TreeError::ReservedName { .. })
        ));

        let mut conflicting: Reserved = Reserved::default();
        conflicting
            .add_name("Text".to_string())
            .expect("the name is new");
        assert!(matches!(
            variant.set_reserved(conflicting),
            Err(TreeError::ReservedName { .. })
        ));
        assert_eq!(variant.reserved(), &reserved);
    }
}
