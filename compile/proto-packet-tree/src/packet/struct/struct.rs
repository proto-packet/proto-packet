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
    /// Returns the first error of the `map` function.
    pub fn try_map_type_tags<E, F>(&mut self, mut map: F) -> Result<(), E>
    where
        F: FnMut(TypeNameRef<'_>, &str, &TypeTag) -> Result<TypeTag, E>,
    {
        for field in &mut self.fields {
            let type_tag: TypeTag = map(
                self.type_name.to_ref(),
                &field.field_name(),
                &field.type_tag,
            )?;
            field.type_tag = type_tag;
        }
        Ok(())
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
