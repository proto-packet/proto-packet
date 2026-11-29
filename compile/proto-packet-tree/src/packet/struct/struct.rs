use crate::{
    Options, StructField, TreeError, TypeName, TypeNameRef, TypeTag, WithFieldName, WithTypeName,
};

/// A struct.
///
/// # Contract
/// - No two fields have the same name.
#[must_use]
#[derive(Clone, Eq, PartialEq, Hash, Debug)]
pub struct Struct {
    pub(crate) comments: Vec<String>,
    pub(crate) options: Options,
    type_name: TypeName,
    fields: Vec<StructField>,
}

impl Struct {
    //! Construction

    /// Creates a new [Struct].
    pub fn new(type_name: TypeName) -> Self {
        Self {
            comments: Vec::default(),
            options: Options::default(),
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
        self.fields.iter().find(|field| field.field_name() == name)
    }

    /// Gets the mutable type tags of the fields.
    pub fn type_tags_mut(&mut self) -> impl Iterator<Item = &mut TypeTag> {
        self.fields
            .iter_mut()
            .map(|field: &mut StructField| &mut field.type_tag)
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
