use crate::{
    Config, StructField, TreeError, TypeName, TypeNameRef, TypeTag, WithFieldName, WithTypeName,
};

/// A struct.
///
/// # Contract
/// - No two fields have the same name.
#[must_use]
#[derive(Clone, Eq, PartialEq, Hash, Debug)]
pub struct Struct {
    pub(crate) comments: Vec<String>,
    pub(crate) config: Config,
    pub(crate) is_deprecated: bool,
    type_name: TypeName,
    fields: Vec<StructField>,
}

impl Struct {
    //! Construction

    /// Creates a new [Struct].
    pub fn new(type_name: TypeName) -> Self {
        Self {
            comments: Vec::default(),
            config: Config::default(),
            is_deprecated: false,
            type_name,
            fields: Vec::default(),
        }
    }
}

impl Struct {
    //! Fields

    /// Gets the fields.
    pub fn fields(&self) -> &[StructField] {
        self.fields.as_slice()
    }

    /// Gets the field with the `name`.
    #[must_use]
    pub fn field_with_name(&self, name: &str) -> Option<&StructField> {
        self.fields
            .iter()
            .find(|field: &&StructField| field.field_name() == name)
    }

    /// Maps the type tag of each field with the `map` function.
    ///
    /// # Note
    /// - The `map` function gets the name of the type, the name of the field and its type tag.
    ///
    /// # Errors
    /// Returns the first error of the `map` function without changing the struct.
    pub fn try_map_type_tags<E, F>(&mut self, mut map: F) -> Result<(), E>
    where
        F: FnMut(TypeNameRef<'_>, &str, &TypeTag) -> Result<TypeTag, E>,
    {
        let mut mapped: Vec<TypeTag> = Vec::with_capacity(self.fields.len());
        self.collect_type_tags(&mut map, &mut mapped)?;
        self.apply_type_tags(&mut mapped.into_iter());
        Ok(())
    }

    /// Collects the mapped type tag of each field into `mapped`.
    pub(crate) fn collect_type_tags<E, F>(
        &self,
        map: &mut F,
        mapped: &mut Vec<TypeTag>,
    ) -> Result<(), E>
    where
        F: FnMut(TypeNameRef<'_>, &str, &TypeTag) -> Result<TypeTag, E>,
    {
        for field in &self.fields {
            mapped.push(map(
                self.type_name.to_ref(),
                &field.field_name(),
                &field.type_tag,
            )?);
        }
        Ok(())
    }

    /// Sets the type tag of each field from `mapped`.
    pub(crate) fn apply_type_tags(&mut self, mapped: &mut impl Iterator<Item = TypeTag>) {
        for field in &mut self.fields {
            if let Some(type_tag) = mapped.next() {
                field.type_tag = type_tag;
            }
        }
    }

    /// Adds the `field`.
    pub fn add_field(&mut self, field: StructField) -> Result<(), TreeError> {
        if self.field_with_name(&field.field_name()).is_some() {
            return Err(TreeError::DuplicateFieldName {
                type_name: self.type_name.clone(),
                field_name: field.field_name().into_owned(),
            });
        }
        self.fields.push(field);
        Ok(())
    }
}

impl WithTypeName for Struct {
    fn type_name(&self) -> TypeNameRef<'_> {
        self.type_name.to_ref()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{FieldName, IntegerType};

    #[test]
    fn fields_duplicates_and_optional_base_type_tag() {
        let mut structure: Struct = Struct::new(TypeName::new("Point").unwrap());
        let required: StructField = StructField::new(
            FieldName::new("x").unwrap(),
            TypeTag::from(IntegerType::UnsignedInt8),
        );
        let optional: StructField = StructField::new(
            FieldName::new("y").unwrap(),
            TypeTag::from(IntegerType::UnsignedInt8).to_option(),
        );
        let nested_optional: StructField = StructField::new(
            FieldName::new("z").unwrap(),
            TypeTag::from(IntegerType::UnsignedInt8)
                .to_option()
                .to_option(),
        );

        assert!(!required.is_optional());
        assert_eq!(
            required.base_type_tag(),
            &TypeTag::from(IntegerType::UnsignedInt8)
        );
        assert!(optional.is_optional());
        assert_eq!(
            optional.base_type_tag(),
            &TypeTag::from(IntegerType::UnsignedInt8)
        );
        assert!(nested_optional.is_optional());
        assert_eq!(
            nested_optional.base_type_tag(),
            &TypeTag::from(IntegerType::UnsignedInt8).to_option()
        );

        structure.add_field(required.clone()).unwrap();
        structure.add_field(optional.clone()).unwrap();
        assert_eq!(structure.fields(), &[required.clone(), optional]);
        assert_eq!(structure.field_with_name("x"), Some(&required));
        assert_eq!(structure.field_with_name("missing"), None);

        assert!(matches!(
            structure.add_field(StructField::new(
                FieldName::new("x").unwrap(),
                TypeTag::from(IntegerType::SignedInt8),
            )),
            Err(TreeError::DuplicateFieldName { .. })
        ));
    }
}
