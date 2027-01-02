use crate::{
    Config, MessageField, Reserved, TaggedMember, TreeError, TypeName, TypeNameRef, TypeTag,
    WithFieldName, WithTypeName,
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
    pub(crate) config: Config,
    pub(crate) is_deprecated: bool,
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
            config: Config::default(),
            is_deprecated: false,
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
    #[must_use]
    pub fn field_with_name(&self, name: &str) -> Option<&MessageField> {
        self.fields
            .iter()
            .find(|field: &&MessageField| field.field_name() == name)
    }

    /// Gets the field with the `tag_number`.
    #[must_use]
    pub fn field_with_tag_number(&self, tag_number: NonZeroU16) -> Option<&MessageField> {
        self.fields
            .iter()
            .find(|field: &&MessageField| field.tag_number() == tag_number)
    }

    /// Adds the `field`.
    pub fn add_field(&mut self, field: MessageField) -> Result<(), TreeError> {
        field.can_add_to(&self.type_name, &self.reserved, &self.fields)?;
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

impl WithTypeName for Message {
    fn type_name(&self) -> TypeNameRef<'_> {
        self.type_name.to_ref()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{GeneralType, TagRange, WithReserved, field_name, tag, type_name};

    #[test]
    fn rejects_duplicate_and_reserved_fields() {
        let mut message: Message = Message::new(type_name("Note"));
        let mut reserved: Reserved = Reserved::default();
        reserved
            .add_tag_range(TagRange::from(tag(5)))
            .expect("the tags are new");
        reserved
            .add_name("old_text".to_string())
            .expect("the name is new");
        message
            .set_reserved(reserved.clone())
            .expect("no member is reserved");

        let text: MessageField = MessageField::new(
            field_name("text"),
            TypeTag::from(GeneralType::String),
            tag(1),
        );
        message.add_field(text.clone()).expect("the field is new");
        assert_eq!(message.fields(), std::slice::from_ref(&text));
        assert_eq!(message.field_with_name("text"), Some(&text));
        assert_eq!(message.field_with_tag_number(tag(1)), Some(&text));
        assert_eq!(message.field_with_tag_number(tag(2)), None);

        assert!(matches!(
            message.add_field(MessageField::new(
                field_name("text"),
                TypeTag::from(GeneralType::Boolean),
                tag(2),
            )),
            Err(TreeError::DuplicateFieldName { .. })
        ));
        assert!(matches!(
            message.add_field(MessageField::new(
                field_name("other"),
                TypeTag::from(GeneralType::Boolean),
                tag(1),
            )),
            Err(TreeError::DuplicateTagNumber { .. })
        ));
        assert!(matches!(
            message.add_field(MessageField::new(
                field_name("other"),
                TypeTag::from(GeneralType::Boolean),
                tag(5),
            )),
            Err(TreeError::ReservedTagNumber { .. })
        ));
        assert!(matches!(
            message.add_field(MessageField::new(
                field_name("old_text"),
                TypeTag::from(GeneralType::Boolean),
                tag(2),
            )),
            Err(TreeError::ReservedName { .. })
        ));

        let mut conflicting: Reserved = Reserved::default();
        conflicting
            .add_tag_range(TagRange::from(tag(1)))
            .expect("the tags are new");
        assert!(matches!(
            message.set_reserved(conflicting),
            Err(TreeError::ReservedTagNumber { .. })
        ));
        assert_eq!(message.reserved(), &reserved);
    }
}
