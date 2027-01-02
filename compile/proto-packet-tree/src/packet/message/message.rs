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

    /// Maps the type tag of each field with the `map` function.
    ///
    /// # Note
    /// - The `map` function gets the name of the type, the name of the field and its type tag.
    ///
    /// # Errors
    /// Returns the first error of the `map` function without changing the message.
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
    pub fn add_field(&mut self, field: MessageField) -> Result<(), TreeError> {
        field.can_add_to(&self.type_name, &self.reserved, &self.fields)?;
        self.fields.push(field);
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
    use crate::{FieldName, GeneralType, TagRange, WithReserved};

    fn tag(value: u16) -> NonZeroU16 {
        NonZeroU16::new(value).unwrap()
    }

    #[test]
    fn fields_duplicates_and_reserved_checks() {
        let mut message: Message = Message::new(TypeName::new("Note").unwrap());
        let mut reserved: Reserved = Reserved::default();
        reserved.add_tag_range(TagRange::from(tag(5))).unwrap();
        reserved.add_name("old_text".to_string()).unwrap();
        message.set_reserved(reserved.clone()).unwrap();

        let text: MessageField = MessageField::new(
            FieldName::new("text").unwrap(),
            TypeTag::from(GeneralType::String),
            tag(1),
        );
        message.add_field(text.clone()).unwrap();
        assert_eq!(message.fields(), std::slice::from_ref(&text));
        assert_eq!(message.field_with_name("text"), Some(&text));
        assert_eq!(message.field_with_tag_number(tag(1)), Some(&text));
        assert_eq!(message.field_with_tag_number(tag(2)), None);

        assert!(matches!(
            message.add_field(MessageField::new(
                FieldName::new("text").unwrap(),
                TypeTag::from(GeneralType::Boolean),
                tag(2),
            )),
            Err(TreeError::DuplicateFieldName { .. })
        ));
        assert!(matches!(
            message.add_field(MessageField::new(
                FieldName::new("other").unwrap(),
                TypeTag::from(GeneralType::Boolean),
                tag(1),
            )),
            Err(TreeError::DuplicateTagNumber { .. })
        ));
        assert!(matches!(
            message.add_field(MessageField::new(
                FieldName::new("other").unwrap(),
                TypeTag::from(GeneralType::Boolean),
                tag(5),
            )),
            Err(TreeError::ReservedTagNumber { .. })
        ));
        assert!(matches!(
            message.add_field(MessageField::new(
                FieldName::new("old_text").unwrap(),
                TypeTag::from(GeneralType::Boolean),
                tag(2),
            )),
            Err(TreeError::ReservedName { .. })
        ));

        let mut conflicting: Reserved = Reserved::default();
        conflicting.add_tag_range(TagRange::from(tag(1))).unwrap();
        assert!(matches!(
            message.set_reserved(conflicting),
            Err(TreeError::ReservedTagNumber { .. })
        ));
        assert_eq!(message.reserved(), &reserved);
    }
}
