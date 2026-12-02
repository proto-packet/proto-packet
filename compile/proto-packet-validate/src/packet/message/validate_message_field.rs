use crate::{SchemaFileValidator, ValidateError};
use proto_packet_parse::MessageFieldTree;
use proto_packet_tree::{
    FieldName, MessageField, TypeTag, WithConfig, WithDeprecated, WithTypeTag,
};
use std::num::NonZeroU16;

impl SchemaFileValidator<'_> {
    //! Message Fields

    /// Validates a message field.
    pub fn validate_message_field(
        &self,
        tree: &MessageFieldTree,
    ) -> Result<MessageField, ValidateError> {
        let field_name: FieldName = self.validate_name(tree.field_name)?;
        let type_tag: TypeTag = self.validate_type_tag(&tree.type_tag)?;
        let is_boxed: bool = self.validate_box(tree.boxed, &type_tag)?;
        let tag_number: NonZeroU16 = self.validate_tag_number(tree.tag_number)?;
        let mut field: MessageField = MessageField::new(field_name, type_tag, tag_number)
            .with_boxed(is_boxed)
            .with_config(self.validate_config(&tree.config)?)
            .with_deprecated(tree.deprecated.is_some());
        self.add_comments(&mut field, &tree.comments);
        Ok(field)
    }
}
