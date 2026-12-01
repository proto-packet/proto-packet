use crate::{SchemaFileValidator, ValidateError, ValidateMember};
use proto_packet_parse::{MessageFieldTree, MessageTree};
use proto_packet_tree::{FieldName, Message, MessageField, TreeError, TypeName};

impl ValidateMember for MessageFieldTree {
    type TypeDec = Message;
    type Member = MessageField;

    fn new_type_dec(type_name: TypeName) -> Message {
        Message::new(type_name)
    }

    fn validate(&self, validator: &SchemaFileValidator<'_>) -> Result<MessageField, ValidateError> {
        validator.validate_message_field(self)
    }

    fn add_member(message: &mut Message, field: MessageField) -> Result<(), TreeError> {
        message.add_field(field)
    }

    fn validate_reserved(
        validator: &SchemaFileValidator<'_>,
        message: Option<&mut Message>,
        tree: &MessageTree,
        errors: &mut Vec<ValidateError>,
    ) {
        validator.validate_type_reserved::<FieldName, Message>(
            message,
            tree.type_name,
            &tree.reserved,
            errors,
        );
    }

    fn member_error(
        validator: &SchemaFileValidator<'_>,
        error: TreeError,
        tree: &MessageTree,
        index: usize,
    ) -> ValidateError {
        let field: &MessageFieldTree = &tree.members[index];
        validator.tagged_member_error(
            error,
            field.field_name,
            field.tag_number,
            tree.members[..index]
                .iter()
                .map(|earlier: &MessageFieldTree| (earlier.field_name, earlier.tag_number)),
            &tree.reserved,
        )
    }
}
