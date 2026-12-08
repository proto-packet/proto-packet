use crate::rust::{
    Form, MemberContext, MessageContext, MessageFieldContext, ProjectContext, RustGenerator,
};
use crate::{SchemaWriter, message_tag_order};
use code_gen::Block;
use proto_packet_tree::{
    Message, MessageField, QualifiedNameRef, WithDeprecated, WithFieldName, WithTypeName,
    WithTypeTag,
};

impl RustGenerator {
    //! Constants

    /// The name of the field of a native message with the fields its type doesn't have.
    ///
    /// # Note
    /// - A name in a schema can't end with an underscore, so no field of a message has it.
    pub(crate) const UNKNOWN_FIELDS: &str = "unknown_fields_";

    /// The name of the getter of the unknown fields of a native message.
    pub(crate) const UNKNOWN_FIELDS_GETTER: &str = "unknown_fields";

    /// The name of the function of a native message that encodes its fields with an encoder.
    ///
    /// # Note
    /// - Only a field named like a function has a getter that ends with `_`.
    /// - No field is named `encode_fields`, so the name can't conflict.
    pub(crate) const ENCODE_FIELDS: &str = "encode_fields_";

    /// The name of the function of a native message that encodes it with its unknown fields.
    pub(crate) const ENCODE_UNKNOWN_FIELDS: &str = "encode_unknown_fields_";

    /// The name of the function of a native message that decodes each field by its tag number.
    ///
    /// # Note
    /// - The function decodes a message with most of the fields of its type.
    pub(crate) const DECODE_BY_TAG: &str = "decode_by_tag_";
}

impl RustGenerator {
    //! Messages

    /// Generates the code of each form of the `message` with the `name`.
    pub(crate) fn gen_message(
        &self,
        project_context: &ProjectContext,
        name: QualifiedNameRef<'_>,
        message: &Message,
    ) -> Vec<(Form, Block)> {
        let context: MessageContext = self.message_context(project_context, name, message);
        Form::MESSAGE
            .into_iter()
            .map(|form: Form| (form, self.gen_message_form(&context, form)))
            .collect()
    }

    /// Generates the code of the `form` of the message.
    ///
    /// # Note
    /// - A message has no mut, so those forms have no code.
    fn gen_message_form(&self, context: &MessageContext, form: Form) -> Block {
        let mut block: Block = self.gen_field_lints(context);
        match form {
            Form::Native => self.gen_message_native(context, &mut block),
            Form::Ref => self.gen_message_ref(context, &mut block),
            Form::Buf => self.gen_message_buf(context, &mut block),
            Form::View => self.gen_view(context, Vec::default(), &mut block),
            Form::Builder => self.gen_message_builder(context, &mut block),
            Form::Mut | Form::ViewMut => {}
        }
        block
    }

    /// Creates the context of the `message` with the `name`, in the `project_context`.
    fn message_context(
        &self,
        project_context: &ProjectContext,
        name: QualifiedNameRef<'_>,
        message: &Message,
    ) -> MessageContext {
        let by_tag: Vec<usize> = message_tag_order(message);
        let tag_numbers: Vec<u16> = by_tag
            .iter()
            .map(|index: &usize| message.fields()[*index].tag_number().get())
            .collect();
        let fields: Vec<MessageFieldContext> = message
            .fields()
            .iter()
            .map(|field: &MessageField| {
                self.message_field_context(project_context, field, tag_numbers.as_slice())
            })
            .collect();
        MessageContext::new(
            message.type_name().to_string(),
            Self::LANGUAGE.type_name(message).to_string(),
            SchemaWriter.message_text(message),
            fields,
            by_tag,
            project_context.levels().named_levels(name),
        )
        .with_builder_borrowed(project_context.is_builder_borrowed(name))
        .with_deprecated(message.is_deprecated())
    }

    /// Creates the context of the message `field`, in the `project_context`.
    ///
    /// # Note
    /// - The `tag_numbers` are those of every field of the message, from smallest to largest.
    /// - The high index of a field is the number of high tags in the `tag_numbers` before its tag.
    fn message_field_context(
        &self,
        project_context: &ProjectContext,
        field: &MessageField,
        tag_numbers: &[u16],
    ) -> MessageFieldContext {
        let member: MemberContext = self.member_context(
            project_context,
            field,
            field.field_name().value(),
            field.type_tag(),
            field.is_boxed(),
            true,
        );
        let tag_number: u16 = field.tag_number().get();
        let high_index: usize = tag_numbers
            .iter()
            .filter(|tag: &&u16| MessageFieldContext::is_high_tag(**tag) && **tag < tag_number)
            .count();
        MessageFieldContext::new(member, tag_number, high_index)
    }
}
