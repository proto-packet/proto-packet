use crate::rust::{
    Form, MessageContext, MessageFieldContext, RustGenerator, TypeDecContext, TypedField,
};
use code_gen::rust::{
    Access, Function, ImplBlock, Receiver, Signature, WithAccess, WithAttributes, WithComments,
    WithFunctions, WithGenerics, WithReceiver, WithResult,
};
use code_gen::{Block, WithStatements};

impl RustGenerator {
    //! Message Refs

    /// Generates the code of the ref form of the message into the `block`.
    pub(crate) fn gen_message_ref(&self, context: &MessageContext, block: &mut Block) {
        let native: String = self.form_ident(context, Form::Native);

        block.add_statement(self.gen_ref_dec(context));
        block.add_empty_line();
        block.add_statement(self.gen_message_validation(context));
        block.add_empty_line();
        block.add_statement(self.gen_ref_construction(context));
        block.add_empty_line();
        block.add_statement(self.gen_ref_eq_native(context));
        if self.has_writers() {
            block.add_empty_line();
            block.add_statement(self.gen_ref_eq_buf(context));
        }
        block.add_empty_line();
        block.add_statement(
            self.gen_ref_conversions(context)
                .with_function(self.gen_ref_as_message()),
        );
        if !context.fields().is_empty() {
            block.add_empty_line();
            block.add_statement(self.gen_message_ref_fields(context));
        }
        block.add_empty_line();
        block.add_statement(self.gen_encoded_form_encoding(context, self.ref_type(context, "'_")));
        block.add_empty_line();
        block.add_statement(self.gen_ref_decoding(
            context,
            format!("unsafe {{ super::{native}::decode_unchecked(self.bytes) }}"),
        ));
        block.add_empty_line();
        block.add_statement(self.gen_encoded_form_source(context, self.ref_type(context, "'_")));
    }

    /// Generates the impl block with the validation, for the buf too.
    ///
    /// # Note
    /// - The tag, the end and the value of a field are checked together, in one pass.
    /// - A field with a tag number the message has is checked as its type.
    /// - A field with an unknown tag number isn't checked, since its type isn't known.
    fn gen_message_validation(&self, context: &MessageContext) -> ImplBlock {
        let mut validate: Function = self.gen_ref_validate(context, false);
        let fields: Vec<&MessageFieldContext> = context.fields_by_tag().collect();
        match fields.as_slice() {
            [] => {
                validate.add_literal(format!("{}::MessageRef::validate(bytes)", Self::MESSAGE));
            }
            fields => {
                validate.add_literal(format!(
                    "let mut fields: {0}::MessageValidator<'_> = {0}::MessageValidator::new(bytes)?;",
                    Self::SUPPORT
                ));
                validate.add_literal(format!(
                    "while let Some(field) = fields.next_field()? {{ {} }}",
                    self.message_fields_check(context, fields)
                ));
                validate.add_literal("Ok(())");
            }
        }
        self.gen_ref_validation_block(context, validate)
    }

    /// Gets the statement that checks the `field` of an encoded message as one of the `fields`.
    ///
    /// # Note
    /// - A `field` without the tag number of one of the `fields` isn't checked.
    /// - A message with one field has no `match`, since clippy lints a `match` with one case.
    /// - A value of a field is a level below the message.
    fn message_fields_check(
        &self,
        context: &MessageContext,
        fields: &[&MessageFieldContext],
    ) -> String {
        let check = |field: &MessageFieldContext| -> String {
            if self.is_nested_field(context, field) {
                format!(
                    "field.validate_value_nested::<{}>(levels - 1)?",
                    field.value_type()
                )
            } else {
                format!("field.validate_value::<{}>()?", field.value_type())
            }
        };
        match fields {
            [field] => format!(
                "if field.tag() == {} {{ {}; }}",
                field.tag_number(),
                check(field)
            ),
            fields => {
                let arms: String = fields
                    .iter()
                    .map(|field: &&MessageFieldContext| {
                        format!("{} => {},", field.tag_number(), check(field))
                    })
                    .collect::<Vec<String>>()
                    .join("\n");
                format!("match field.tag() {{ {arms}\n_ => {{}} }}")
            }
        }
    }

    /// Generates the conversion of the ref to the encoded message of the runtime.
    ///
    /// # Note
    /// - The encoded message has every field by its tag number.
    fn gen_ref_as_message(&self) -> Function {
        let signature: Signature = Signature::from("as_message")
            .with_receiver(Receiver::Borrowed)
            .with_result(format!("{}::MessageRef<'a>", Self::MESSAGE));
        Function::from(signature)
            .with_comment(" Gets the encoded message, with each field by its tag number.")
            .with_attribute("inline")
            .with_access(Access::Public)
            .with_const(true)
            .with_literal(format!(
                "unsafe {{ {}::MessageRef::new_unchecked(self.bytes) }}",
                Self::MESSAGE
            ))
    }

    /// Generates the impl block with the getters of the fields.
    ///
    /// # Note
    /// - A getter finds a field with a bit by its bit.
    /// - A getter finds a field with a high tag by a binary search of the high tags.
    /// - The search starts where the high tag is in a message that has all its high tags.
    fn gen_message_ref_fields(&self, context: &MessageContext) -> ImplBlock {
        let mut fields: ImplBlock = ImplBlock::from(self.ref_type(context, "'a"))
            .with_generic("'a")
            .with_comment(" Fields");
        for field in context.fields() {
            let signature: Signature = Signature::from(self.getter_ident(field))
                .with_receiver(Receiver::Borrowed)
                .with_result(self.field_getter_type(field, Form::Ref, "'a"));
            fields.add_function(
                self.gen_field_getter(field, Form::Ref, signature)
                    .with_literal(format!(
                        "unsafe {{ self.as_message().read_unchecked::<{}>({}, {}) }}",
                        field.value_type(),
                        field.tag_number(),
                        field.high_index()
                    )),
            );
        }
        fields
    }
}
