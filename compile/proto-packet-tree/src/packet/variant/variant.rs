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

    /// Maps the type tag of each case with the `map` function.
    ///
    /// # Note
    /// - The `map` function gets the name of the type, the name of the case and its type tag.
    /// - A case without a value has no type tag to map.
    ///
    /// # Errors
    /// Returns the first error of the `map` function without changing the variant.
    pub fn try_map_type_tags<E, F>(&mut self, mut map: F) -> Result<(), E>
    where
        F: FnMut(TypeNameRef<'_>, &str, &TypeTag) -> Result<TypeTag, E>,
    {
        let mut mapped: Vec<TypeTag> = Vec::with_capacity(self.cases.len());
        self.collect_type_tags(&mut map, &mut mapped)?;
        self.apply_type_tags(&mut mapped.into_iter());
        Ok(())
    }

    /// Collects the mapped type tag of each valued case into `mapped`.
    pub(crate) fn collect_type_tags<E, F>(
        &self,
        map: &mut F,
        mapped: &mut Vec<TypeTag>,
    ) -> Result<(), E>
    where
        F: FnMut(TypeNameRef<'_>, &str, &TypeTag) -> Result<TypeTag, E>,
    {
        for case in &self.cases {
            if let Some(type_tag) = case.type_tag() {
                mapped.push(map(self.type_name.to_ref(), &case.case_name(), type_tag)?);
            }
        }
        Ok(())
    }

    /// Sets the type tag of each valued case from `mapped`.
    pub(crate) fn apply_type_tags(&mut self, mapped: &mut impl Iterator<Item = TypeTag>) {
        for case in &mut self.cases {
            if case.type_tag().is_some()
                && let Some(type_tag) = mapped.next()
            {
                case.set_value_type_tag(type_tag);
            }
        }
    }

    /// Adds the `case`.
    pub fn add_case(&mut self, case: VariantCase) -> Result<(), TreeError> {
        case.can_add_to(&self.type_name, &self.reserved, &self.cases)?;
        self.cases.push(case);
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
    use crate::{CaseName, GeneralType, TagRange, WithReserved};

    fn tag(value: u16) -> NonZeroU16 {
        NonZeroU16::new(value).unwrap()
    }

    #[test]
    fn cases_duplicates_and_reserved_checks() {
        let mut variant: Variant = Variant::new(TypeName::new("Value").unwrap());
        let mut reserved: Reserved = Reserved::default();
        reserved.add_tag_range(TagRange::from(tag(7))).unwrap();
        reserved.add_name("Old".to_string()).unwrap();
        variant.set_reserved(reserved.clone()).unwrap();

        let empty: VariantCase = VariantCase::new(CaseName::new("Empty").unwrap(), None, tag(1));
        let text: VariantCase = VariantCase::new_boxed(
            CaseName::new("Text").unwrap(),
            TypeTag::from(GeneralType::String),
            tag(2),
        );
        variant.add_case(empty.clone()).unwrap();
        variant.add_case(text.clone()).unwrap();

        assert_eq!(variant.cases(), &[empty, text.clone()]);
        assert_eq!(variant.case_with_name("Text"), Some(&text));
        assert_eq!(variant.case_with_tag_number(tag(2)), Some(&text));
        assert_eq!(variant.case_with_tag_number(tag(3)), None);

        assert!(matches!(
            variant.add_case(VariantCase::new(
                CaseName::new("Empty").unwrap(),
                None,
                tag(3)
            )),
            Err(TreeError::DuplicateCaseName { .. })
        ));
        assert!(matches!(
            variant.add_case(VariantCase::new(
                CaseName::new("Other").unwrap(),
                None,
                tag(1)
            )),
            Err(TreeError::DuplicateTagNumber { .. })
        ));
        assert!(matches!(
            variant.add_case(VariantCase::new(
                CaseName::new("Other").unwrap(),
                None,
                tag(7)
            )),
            Err(TreeError::ReservedTagNumber { .. })
        ));
        assert!(matches!(
            variant.add_case(VariantCase::new(
                CaseName::new("Old").unwrap(),
                None,
                tag(3)
            )),
            Err(TreeError::ReservedName { .. })
        ));

        let mut conflicting: Reserved = Reserved::default();
        conflicting.add_name("Text".to_string()).unwrap();
        assert!(matches!(
            variant.set_reserved(conflicting),
            Err(TreeError::ReservedName { .. })
        ));
        assert_eq!(variant.reserved(), &reserved);
    }
}
