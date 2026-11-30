use crate::{SchemaFileValidator, ValidateError};
use proto_packet_parse::{MessageFieldTree, MessageTree};
use proto_packet_tree::{Config, FieldName, Message, MessageField};

impl SchemaFileValidator<'_> {
    //! Messages

    /// Validates a message.
    ///
    /// # Note
    /// - The errors of every part & every field are returned.
    pub fn validate_message(&self, tree: &MessageTree) -> Result<Message, Vec<ValidateError>> {
        let mut errors: Vec<ValidateError> = Vec::default();
        let mut message: Option<Message> =
            self.validate_new_type(tree.type_name, Message::new, &mut errors);
        let config: Config = self.validate_type_config(&tree.config, &mut errors);
        self.validate_type_reserved::<FieldName, Message>(
            message.as_mut(),
            tree.type_name,
            &tree.reserved,
            &mut errors,
        );
        self.add_message_fields(tree, message.as_mut(), &mut errors);
        self.finish_type(message, config, &tree.comments, errors)
    }

    /// Validates the fields of the message `tree` & adds them to the `message`.
    fn add_message_fields(
        &self,
        tree: &MessageTree,
        mut message: Option<&mut Message>,
        errors: &mut Vec<ValidateError>,
    ) {
        for (index, field_tree) in tree.members.iter().enumerate() {
            let field: MessageField = match self.validate_message_field(field_tree) {
                Ok(field) => field,
                Err(error) => {
                    errors.push(error);
                    continue;
                }
            };
            if let Some(message) = message.as_deref_mut()
                && let Err(error) = message.add_field(field)
            {
                errors.push(
                    self.tagged_member_error(
                        error,
                        field_tree.field_name,
                        field_tree.tag_number,
                        tree.members[..index]
                            .iter()
                            .map(|earlier: &MessageFieldTree| {
                                (earlier.field_name, earlier.tag_number)
                            }),
                        &tree.reserved,
                    ),
                );
            }
        }
    }
}
