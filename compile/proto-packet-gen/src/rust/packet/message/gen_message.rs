use crate::SchemaWriter;
use crate::rust::{Form, MessageContext, MessageFieldContext, ProjectContext, RustGenerator};
use code_gen::Block;
use code_gen::rust::RustType;
use proto_packet_tree::{
    Message, MessageField, QualifiedNameRef, WithFieldName, WithTypeName, WithTypeTag,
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
    /// - The name ends with `_` like [RustGenerator::UNKNOWN_FIELDS], so no getter has it.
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
        let mut block: Block = self.gen_lints(context);
        match form {
            Form::Native => self.gen_message_native(context, &mut block),
            Form::Ref => self.gen_message_ref(context, &mut block),
            Form::Buf => self.gen_message_buf(context, &mut block),
            Form::View => self.gen_view(context, &mut block),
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
        let mut tag_numbers: Vec<u16> = message
            .fields()
            .iter()
            .map(|field: &MessageField| field.tag_number().get())
            .collect();
        tag_numbers.sort_unstable();
        let fields: Vec<MessageFieldContext> = message
            .fields()
            .iter()
            .map(|field: &MessageField| {
                let rust_type: RustType = self.rust_type(field.type_tag());
                let value_type: String = rust_type.to_string();
                let is_boxed: bool =
                    self.is_field_boxed(project_context, field.is_boxed(), field.type_tag());
                let rust_name: &str = self.rust_name(field, field.field_name().value());
                MessageFieldContext::new(
                    field.field_name().to_string(),
                    rust_name.to_string(),
                    self.ident(rust_name),
                    field.type_tag().clone(),
                    self.field_kind(project_context, field.type_tag()),
                    project_context.levels().type_levels(field.type_tag()),
                    rust_type.to_option(),
                    value_type,
                    field.tag_number().get(),
                    tag_numbers.partition_point(|tag: &u16| *tag < field.tag_number().get()),
                )
                .with_boxed(is_boxed)
                .with_builder_type(self.builder_type(
                    project_context,
                    field.type_tag(),
                    is_boxed,
                ))
            })
            .collect();
        MessageContext::new(
            message.type_name().to_string(),
            self.rust_name(message, message.type_name().value())
                .to_string(),
            SchemaWriter.message_text(message),
            fields,
            project_context.levels().named_levels(name),
        )
    }
}
