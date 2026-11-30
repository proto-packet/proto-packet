use crate::rust::{
    FieldKind, Form, MessageContext, MessageFieldContext, RustGenerator, TypeDecContext, TypedField,
};
use code_gen::rust::{
    Access, Function, ImplBlock, Receiver, Signature, Var, WithAccess, WithComments, WithFunctions,
    WithReceiver, WithResult, WithVarParams,
};
use code_gen::{Block, WithStatements};

impl RustGenerator {
    //! Message Bufs

    /// Generates the code of the buf form of the message into the `block`.
    pub(crate) fn gen_message_buf(&self, context: &MessageContext, block: &mut Block) {
        let buf: String = self.form_ident(context, Form::Buf);

        block.add_statement(self.gen_buf_dec(context));
        block.add_empty_line();
        block.add_statement(self.gen_buf_construction(context));
        block.add_empty_line();
        block.add_statement(self.gen_buf_try_from(context));
        block.add_empty_line();
        block.add_statement(self.gen_buf_eq_native(context));
        block.add_empty_line();
        block.add_statement(self.gen_buf_eq_ref(context));
        block.add_empty_line();
        block.add_statement(self.gen_buf_conversions(context));
        if !context.fields().is_empty() {
            block.add_empty_line();
            block.add_statement(self.gen_message_buf_fields(context));
        }
        block.add_empty_line();
        block.add_statement(self.gen_encoded_form_encoding(context, buf.as_str()));
        block.add_empty_line();
        block.add_statement(self.gen_buf_decoding(context));
    }

    /// Generates the impl block with the setters of the fields.
    ///
    /// # Note
    /// - A setter writes the message again.
    /// - A field that is added or removed changes the size of the tags & the ends.
    /// - A setter takes a borrowed value & can fail.
    /// - An absent value removes the field.
    /// - A buf is a message that nothing holds, so a value that is set is a level below the first.
    /// - Only a value of a message that counts its levels can be too deep in a buf.
    fn gen_message_buf_fields(&self, context: &MessageContext) -> ImplBlock {
        let mut fields: ImplBlock =
            ImplBlock::from(self.form_ident(context, Form::Buf)).with_comment(" Fields");
        for field in context.fields() {
            let signature: Signature = Signature::from(self.setter_ident(field))
                .with_receiver(Receiver::BorrowedMut)
                .with_param(Var::from((
                    "value",
                    self.field_getter_type(field, Form::Native, ""),
                )))
                .with_result(format!("Result<(), {}>", Self::DECODE_ERROR));
            let setter: Function = Function::from(signature)
                .with_comment(format!(" Sets the `{}` field.", field.name()))
                .with_comment("")
                .with_comment(" # Errors")
                .with_comment(if self.is_nested_field(context, field) {
                    " Returns an error if the message would be too large or have too many levels."
                } else {
                    " Returns an error if the message would be too large."
                })
                .with_access(Access::Public)
                .with_literal(self.message_set_expression(field));
            fields.add_function(setter);
        }
        for setter in self.gen_message_buf_element_setters(context) {
            fields.add_function(setter);
        }
        fields
    }

    /// Gets the expression that sets the `field` of the buf to the `value` of its setter.
    ///
    /// # Note
    /// - A string & a list are borrowed as a `str` & a slice, which have functions of their own.
    /// - A value is `Copy`, so it is borrowed here.
    fn message_set_expression(&self, field: &MessageFieldContext) -> String {
        let (function, value): (&str, &str) = match field.kind() {
            FieldKind::String => ("set_string_field_unchecked", "value"),
            FieldKind::List { .. } => ("set_list_field_unchecked", "value"),
            FieldKind::Value | FieldKind::Enum => ("set_field_unchecked", "value.as_ref()"),
            FieldKind::Struct { .. }
            | FieldKind::Array { .. }
            | FieldKind::Map { .. }
            | FieldKind::Element { .. } => ("set_field_unchecked", "value"),
        };
        format!(
            "unsafe {{ {}::{function}(&mut self.bytes, {}, {value}) }}",
            Self::MESSAGE,
            field.tag_number()
        )
    }
}
