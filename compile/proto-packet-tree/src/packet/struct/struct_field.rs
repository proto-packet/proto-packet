use crate::{Config, FieldName, FieldNameRef, TypeTag, WithFieldName};

/// A field of a struct.
#[must_use]
#[derive(Clone, Eq, PartialEq, Hash, Debug)]
pub struct StructField {
    pub(crate) comments: Vec<String>,
    pub(crate) config: Config,
    pub(crate) is_deprecated: bool,
    field_name: FieldName,
    pub(crate) type_tag: TypeTag,
    pub(crate) is_boxed: bool,
}

impl StructField {
    //! Construction

    /// Creates a new [StructField].
    pub fn new(field_name: FieldName, type_tag: TypeTag) -> Self {
        Self {
            comments: Vec::default(),
            config: Config::default(),
            is_deprecated: false,
            field_name,
            type_tag,
            is_boxed: false,
        }
    }
}

impl StructField {
    //! Optional

    /// Checks if the field is optional.
    ///
    /// # Note
    /// - Only the outer `option` makes the field optional. (ex: `option<option<u8>>`)
    #[must_use]
    pub const fn is_optional(&self) -> bool {
        matches!(self.type_tag, TypeTag::Option { .. })
    }

    /// Gets the type tag of the field without its outer `option`.
    pub fn base_type_tag(&self) -> &TypeTag {
        match &self.type_tag {
            TypeTag::Option { base } => base,
            type_tag => type_tag,
        }
    }
}

impl WithFieldName for StructField {
    fn field_name(&self) -> FieldNameRef<'_> {
        self.field_name.to_ref()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{IntegerType, field_name};

    #[test]
    fn only_the_outer_option_is_optional() {
        let required: TypeTag = TypeTag::from(IntegerType::UnsignedInt8);
        let optional: TypeTag = required.clone().to_option();
        let nested: TypeTag = optional.clone().to_option();
        let test_cases: [(&TypeTag, bool, &TypeTag); 3] = [
            (&required, false, &required),
            (&optional, true, &required),
            (&nested, true, &optional),
        ];
        for (type_tag, is_optional, base) in test_cases {
            let field: StructField = StructField::new(field_name("x"), type_tag.clone());
            assert_eq!(field.is_optional(), is_optional, "{type_tag}");
            assert_eq!(field.base_type_tag(), base, "{type_tag}");
        }
    }
}
