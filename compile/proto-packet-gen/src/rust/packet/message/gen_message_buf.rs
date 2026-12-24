use crate::rust::{
    FieldKind, Form, MessageContext, MessageFieldContext, Rewrite, RustGenerator, TypeDecContext,
    TypedField,
};
use code_gen::rust::{
    Function, ImplBlock, Receiver, Signature, Var, WithComments, WithFunctions, WithReceiver,
    WithVarParams,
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
        block.add_statement(self.gen_message_buf_removal(context));
        block.add_empty_line();
        block.add_statement(self.gen_encoded_form_encoding(context, buf.as_str()));
        block.add_empty_line();
        block.add_statement(self.gen_buf_decoding(context));
        block.add_empty_line();
        block.add_statement(self.gen_encoded_form_source(context, buf.as_str()));
    }

    /// Generates the impl block with the setters of the fields.
    ///
    /// # Note
    /// - A setter sets the field in place, and moves the bytes after it when its size changes.
    /// - A field that is added or removed changes the size of the ends, and of the high tags for
    ///   one.
    /// - A setter takes what the getter of the native message gives, and can fail.
    /// - A struct, a message, a variant, a list, a set or a map is set from any source of it.
    /// - Such a field has a clear function, since its setter takes no `Option`.
    /// - An absent value removes the field.
    fn gen_message_buf_fields(&self, context: &MessageContext) -> ImplBlock {
        let mut fields: ImplBlock =
            ImplBlock::from(self.form_ident(context, Form::Buf)).with_comment(" Fields");
        for field in context.fields() {
            let is_source: bool = self.is_source_setter(field);
            let signature: Signature = if is_source {
                self.source_setter_signature(self.setter_ident(field), field)
            } else {
                Signature::from(self.setter_ident(field))
                    .with_receiver(Receiver::BorrowedMut)
                    .with_param(Var::from((
                        "value",
                        self.field_getter_type(field, Form::Native, ""),
                    )))
            };
            let setter: Function = self
                .gen_fallible_setter(context, field, signature)
                .with_literal(self.message_set_expression(field));
            fields.add_function(setter);
            if is_source {
                fields.add_function(self.gen_message_buf_clear(field));
            }
        }
        for setter in self.gen_message_buf_element_setters(context) {
            fields.add_function(setter);
        }
        fields
    }

    /// Gets the expression that sets the `field` of the buf to the `value` of its setter.
    ///
    /// # Note
    /// - The `value` is optional, and a number or an enum in it is borrowed here.
    /// - A field set from any source has a `value` that isn't optional.
    /// - Such a field is a struct, a message, a variant, a list, a set or a map.
    fn message_set_expression(&self, field: &MessageFieldContext) -> String {
        let value: &str = match field.kind() {
            FieldKind::Value | FieldKind::Enum => "value.as_ref()",
            FieldKind::String | FieldKind::Array { .. } | FieldKind::Element { .. } => "value",
            FieldKind::TypeDec { .. }
            | FieldKind::List { .. }
            | FieldKind::Set { .. }
            | FieldKind::Map { .. } => "Some(value)",
        };
        format!(
            "unsafe {{ {}::set_field_unchecked(&mut self.bytes, {}, {value}) }}",
            Self::SUPPORT,
            self.tag_number_expression(field.tag_number())
        )
    }

    /// Generates the function that clears the `field`, which removes it from the message.
    fn gen_message_buf_clear(&self, field: &MessageFieldContext) -> Function {
        self.gen_clear_function(field, |support: &str| {
            vec![format!(
                "{support}::remove_field_unchecked(&mut self.bytes, {})",
                field.tag_number()
            )]
        })
    }

    /// Generates the element setters of the list, array, set and map fields of a message buf.
    ///
    /// # Note
    /// - An element is set by writing the field again, from the encodings of its other elements.
    /// - A buf is a message that nothing holds, so the element is a level below the first.
    /// - An absent field has no elements, and a set or a map that is absent gets its first one.
    fn gen_message_buf_element_setters(&self, context: &MessageContext) -> Vec<Function> {
        let mut setters: Vec<Function> = Vec::default();
        for field in context
            .fields()
            .iter()
            .filter(|field| field.is_collection())
        {
            let bytes: String = self.optional_field_bytes(field);
            let set: String = format!(
                "{}::set_field_value_unchecked(&mut self.bytes, {}, Some(&encoded))",
                Self::SUPPORT,
                self.tag_number_expression(field.tag_number())
            );
            let rewrite: Rewrite<'_> = Rewrite::new(context.noun(), &bytes, &set);
            setters.extend(self.rewritten_element_setters(field, &rewrite));
        }
        setters
    }

    /// Generates the impl block with the functions that remove fields.
    fn gen_message_buf_removal(&self, context: &MessageContext) -> ImplBlock {
        let remove_field: String = format!(
            "unsafe {{ {}::remove_field_unchecked(&mut self.bytes, tag) }}",
            Self::SUPPORT
        );
        let remove_unknown_fields: String = format!(
            "unsafe {{ {}::remove_unknown_fields_unchecked(&mut self.bytes, &[{}]) }}",
            Self::SUPPORT,
            self.tag_numbers(context).join(", ")
        );
        self.gen_message_removal(context, Form::Buf, remove_field, remove_unknown_fields)
    }
}
