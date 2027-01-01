use crate::{
    CaseName, CaseNameRef, Config, TaggedMember, TreeError, TypeName, TypeNameRef, TypeTag,
    WithCaseName,
};
use std::num::NonZeroU16;

/// The value of a [VariantCase].
#[derive(Clone, Eq, PartialEq, Hash, Debug)]
struct CaseValue {
    type_tag: TypeTag,
    is_boxed: bool,
}

/// A case of a variant.
///
/// # Note
/// - A case without a type has no value. It is only its tag.
/// - Only a case with a value can be boxed.
#[must_use]
#[derive(Clone, Eq, PartialEq, Hash, Debug)]
pub struct VariantCase {
    pub(crate) comments: Vec<String>,
    pub(crate) config: Config,
    pub(crate) is_deprecated: bool,
    case_name: CaseName,
    value: Option<CaseValue>,
    tag_number: NonZeroU16,
}

impl VariantCase {
    //! Construction

    /// Creates a new [VariantCase].
    pub fn new(case_name: CaseName, type_tag: Option<TypeTag>, tag_number: NonZeroU16) -> Self {
        let value: Option<CaseValue> = type_tag.map(|type_tag: TypeTag| CaseValue {
            type_tag,
            is_boxed: false,
        });
        Self::with_value(case_name, value, tag_number)
    }

    /// Creates a new boxed [VariantCase].
    pub fn new_boxed(case_name: CaseName, type_tag: TypeTag, tag_number: NonZeroU16) -> Self {
        let value: Option<CaseValue> = Some(CaseValue {
            type_tag,
            is_boxed: true,
        });
        Self::with_value(case_name, value, tag_number)
    }

    /// Creates a new [VariantCase] with the `value`.
    fn with_value(case_name: CaseName, value: Option<CaseValue>, tag_number: NonZeroU16) -> Self {
        Self {
            comments: Vec::default(),
            config: Config::default(),
            is_deprecated: false,
            case_name,
            value,
            tag_number,
        }
    }
}

impl VariantCase {
    //! Type Tag

    /// Gets the type tag, or `None` when the case has no value.
    #[must_use]
    pub const fn type_tag(&self) -> Option<&TypeTag> {
        match &self.value {
            Some(value) => Some(&value.type_tag),
            None => None,
        }
    }

    /// Checks if the value is boxed.
    #[must_use]
    pub const fn is_boxed(&self) -> bool {
        match &self.value {
            Some(value) => value.is_boxed,
            None => false,
        }
    }

    /// Maps the type tag with the `map` function when the case has a value.
    pub(crate) fn try_map_type_tag<E, F>(
        &mut self,
        type_name: TypeNameRef<'_>,
        map: &mut F,
    ) -> Result<(), E>
    where
        F: FnMut(TypeNameRef<'_>, &str, &TypeTag) -> Result<TypeTag, E>,
    {
        if let Some(value) = &mut self.value {
            value.type_tag = map(type_name, self.case_name.value(), &value.type_tag)?;
        }
        Ok(())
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

impl TaggedMember for VariantCase {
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::GeneralType;

    #[test]
    fn empty_and_valued_cases() {
        let tag: NonZeroU16 = NonZeroU16::new(1).unwrap();
        let empty: VariantCase = VariantCase::new(CaseName::new("None").unwrap(), None, tag);
        assert_eq!(empty.type_tag(), None);
        assert!(!empty.is_boxed());

        let unboxed: VariantCase = VariantCase::new(
            CaseName::new("Text").unwrap(),
            Some(TypeTag::from(GeneralType::String)),
            tag,
        );
        assert_eq!(
            unboxed.type_tag(),
            Some(&TypeTag::from(GeneralType::String))
        );
        assert!(!unboxed.is_boxed());

        let boxed: VariantCase = VariantCase::new_boxed(
            CaseName::new("Text").unwrap(),
            TypeTag::from(GeneralType::String),
            tag,
        );
        assert_eq!(boxed.type_tag(), Some(&TypeTag::from(GeneralType::String)));
        assert!(boxed.is_boxed());
        assert_ne!(unboxed, boxed);
    }
}
