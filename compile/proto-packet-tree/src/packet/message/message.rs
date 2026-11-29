use crate::{
    MessageField, Options, Reserved, TreeError, TypeName, TypeNameRef, TypeTag, WithFieldName,
    WithTypeName,
};
use std::num::NonZeroU16;

/// A message.
///
/// # Contract
/// - No two fields have the same name.
/// - No two fields have the same tag number.
/// - No field has a reserved name or tag number.
#[must_use]
#[derive(Clone, Eq, PartialEq, Hash, Debug)]
pub struct Message {
    pub(crate) comments: Vec<String>,
    pub(crate) options: Options,
    pub(crate) reserved: Reserved,
    pub(crate) type_name: TypeName,
    pub(crate) fields: Vec<MessageField>,
}

impl Message {
    //! Construction

    /// Creates a new [Message].
    pub fn new(type_name: TypeName) -> Self {
        Self {
            comments: Vec::default(),
            options: Options::default(),
            reserved: Reserved::default(),
            type_name,
            fields: Vec::default(),
        }
    }
}

impl Message {
    //! Fields

    /// Gets the fields.
    pub fn fields(&self) -> &[MessageField] {
        self.fields.as_slice()
    }

    /// Gets the field with the `name`.
    pub fn field_with_name(&self, name: &str) -> Option<&MessageField> {
        self.fields.iter().find(|field| field.field_name() == name)
    }

    /// Gets the field with the `tag_number`.
    pub fn field_with_tag_number(&self, tag_number: NonZeroU16) -> Option<&MessageField> {
        self.fields
            .iter()
            .find(|field| field.tag_number() == tag_number)
    }

    /// Gets the mutable type tags of the fields.
    pub fn type_tags_mut(&mut self) -> impl Iterator<Item = &mut TypeTag> {
        self.fields
            .iter_mut()
            .map(|field: &mut MessageField| &mut field.type_tag)
    }

    /// Adds the `field`.
    pub fn add_field(&mut self, field: MessageField) -> Result<(), TreeError> {
        self.can_add_field(&field)?;
        self.fields.push(field);
        Ok(())
    }

    /// Checks if the `field` can be added.
    fn can_add_field(&self, field: &MessageField) -> Result<(), TreeError> {
        if self.field_with_name(&field.field_name()).is_some() {
            return Err(TreeError::DuplicateFieldName {
                type_name: self.type_name.clone(),
                field_name: field.field_name().into_owned(),
            });
        }
        if self.field_with_tag_number(field.tag_number()).is_some() {
            return Err(TreeError::DuplicateTagNumber {
                type_name: self.type_name.clone(),
                tag_number: field.tag_number(),
            });
        }
        self.reserved
            .allows_member(&self.type_name, field.tag_number(), &field.field_name())
    }
}

impl WithTypeName for Message {
    fn type_name(&self) -> TypeNameRef<'_> {
        self.type_name.to_ref()
    }
}
