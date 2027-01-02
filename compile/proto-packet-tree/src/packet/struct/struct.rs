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

    /// Maps the type tag of each field with the `map` function.
    ///
    /// # Note
    /// - The `map` function gets the name of the type, the name of the field and its type tag.
    ///
    /// # Errors
    /// Returns the first error of the `map` function. The fields before it stay mapped.
    pub(crate) fn try_map_type_tags<E, F>(&mut self, mut map: F) -> Result<(), E>
    where
        F: FnMut(TypeNameRef<'_>, &str, &TypeTag) -> Result<TypeTag, E>,
    {
        for field in &mut self.fields {
            field.type_tag = map(
                self.type_name.to_ref(),
                &field.field_name(),
                &field.type_tag,
            )?;
        }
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
    use crate::{IntegerType, field_name, type_name};

    #[test]
    fn rejects_a_duplicate_field() {
        let mut structure: Struct = Struct::new(type_name("Point"));
        let x: StructField =
            StructField::new(field_name("x"), TypeTag::from(IntegerType::UnsignedInt8));
        let y: StructField =
            StructField::new(field_name("y"), TypeTag::from(IntegerType::UnsignedInt8));
        structure.add_field(x.clone()).expect("the field is new");
        structure.add_field(y.clone()).expect("the field is new");
        assert_eq!(structure.fields(), &[x.clone(), y]);
        assert_eq!(structure.field_with_name("x"), Some(&x));
        assert_eq!(structure.field_with_name("missing"), None);

        assert!(matches!(
            structure.add_field(StructField::new(
                field_name("x"),
                TypeTag::from(IntegerType::SignedInt8),
            )),
            Err(TreeError::DuplicateFieldName { .. })
        ));
    }
}
