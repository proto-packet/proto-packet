use crate::rust::{
    Form, MemberContext, MessageContext, MessageFieldContext, ProjectContext, RustGenerator,
};
use crate::{SchemaWriter, message_tag_order};
use code_gen::rust::{
    Access, Function, ImplBlock, Receiver, Signature, Var, WithAccess, WithComments, WithFunctions,
    WithReceiver, WithResult, WithVarParams,
};
use code_gen::{Block, WithStatements};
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

    /// The name of the function that removes a field of a message by its tag number.
    pub(crate) const REMOVE_FIELD: &str = "remove_field";

    /// The name of the function that removes the fields the type of a message doesn't have.
    pub(crate) const REMOVE_UNKNOWN_FIELDS: &str = "remove_unknown_fields";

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

impl RustGenerator {
    //! Removal

    /// Generates the impl block of the `form` with the functions that remove fields.
    ///
    /// # Note
    /// - The `remove_field` expression removes the field with the `tag`, and gets if there was one.
    /// - The `remove_unknown_fields` statement removes the fields the type doesn't have.
    pub(crate) fn gen_message_removal(
        &self,
        context: &MessageContext,
        form: Form,
        remove_field: String,
        remove_unknown_fields: String,
    ) -> ImplBlock {
        let signature: Signature = Signature::from(Self::REMOVE_FIELD)
            .with_receiver(Receiver::BorrowedMut)
            .with_param(Var::from(("tag", "u16")))
            .with_result("bool");
        let remove_field: Function = Function::from(signature)
            .with_comment(" Removes the field with the `tag`. Returns if the message had it.")
            .with_access(Access::Public)
            .with_literal(remove_field);
        let signature: Signature =
            Signature::from(Self::REMOVE_UNKNOWN_FIELDS).with_receiver(Receiver::BorrowedMut);
        let remove_unknown_fields: Function = Function::from(signature)
            .with_comment(" Removes the fields the message type doesn't have.")
            .with_comment("")
            .with_comment(" # Note")
            .with_comment(" - A message in a field keeps its own unknown fields.")
            .with_access(Access::Public)
            .with_semi(remove_unknown_fields);
        ImplBlock::from(self.form_ident(context, form))
            .with_comment(" Removal")
            .with_function(remove_field)
            .with_function(remove_unknown_fields)
    }
}
