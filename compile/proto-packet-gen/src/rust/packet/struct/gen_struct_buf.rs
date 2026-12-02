use crate::rust::{
    Form, RustGenerator, StructContext, StructFieldContext, TypeDecContext, TypedField,
};
use crate::{FieldLayout, FieldPresence};
use code_gen::rust::{
    Access, Function, ImplBlock, Receiver, Signature, Var, WithAccess, WithComments, WithFunctions,
    WithReceiver, WithResult, WithVarParams,
};
use code_gen::{Block, WithStatements};

impl RustGenerator {
    //! Struct Bufs

    /// Generates the code of the buf form of the struct into the `block`.
    pub(crate) fn gen_struct_buf(&self, context: &StructContext, block: &mut Block) {
        block.add_statement(self.gen_buf_dec(context));
        block.add_empty_line();
        block.add_statement(self.gen_buf_construction(context));
        block.add_empty_line();
        block.add_statement(self.gen_buf_from_native(context));
        block.add_empty_line();
        block.add_statement(self.gen_buf_eq_native(context));
        block.add_empty_line();
        block.add_statement(self.gen_buf_eq_ref(context));
        block.add_empty_line();
        block.add_statement(self.gen_buf_conversions(context));
        if !context.fields().is_empty() {
            block.add_empty_line();
            block.add_statement(self.gen_buf_fields(context));
        }
        block.add_empty_line();
        block.add_statement(
            self.gen_encoded_form_encoding(context, self.form_ident(context, Form::Buf)),
        );
        block.add_empty_line();
        block.add_statement(self.gen_buf_decoding(context));
    }

    /// Generates the conversion from the native struct, by encoding it.
    ///
    /// # Note
    /// - A variable-size struct can be too large to encode, so its conversion can fail.
    fn gen_buf_from_native(&self, context: &StructContext) -> ImplBlock {
        if context.layout().is_fixed_size() {
            self.gen_buf_from(context)
        } else {
            self.gen_buf_try_from(context)
        }
    }

    /// Generates the conversion from a fixed-size native struct.
    fn gen_buf_from(&self, context: &StructContext) -> ImplBlock {
        let native: String = self.form_ident(context, Form::Native);
        let size: usize = context.layout().size();
        let value: &str = if size == 0 { "_value" } else { "value" };
        let signature: Signature = Signature::from("from")
            .with_param(Var::from((value, format!("&super::{native}"))))
            .with_result("Self");
        let mut from: Function = Function::from(signature);
        if size == 0 {
            from.add_literal("Self { bytes: Vec::default() }");
        } else {
            from.add_semi(format!("let mut bytes: Vec<u8> = vec![0; {size}]"));
            from.add_semi("unsafe { value.encode_to_slice_unchecked(&mut bytes) }");
            from.add_literal("Self { bytes }");
        }
        ImplBlock::from(self.form_ident(context, Form::Buf))
            .with_for_trait(format!("From<&super::{native}>").as_str())
            .with_function(from)
    }

    /// Generates the impl block with the setters of the fields.
    ///
    /// # Note
    /// - A field in the header is set in place, through the mut.
    /// - A field in the tail replaces its entry, & can change the size of the struct.
    /// - The setter of a field in the tail can fail.
    /// - An optional field in the tail has an empty entry when it is absent.
    /// - The presence bit of an optional field in the tail is set after its entry is.
    fn gen_buf_fields(&self, context: &StructContext) -> ImplBlock {
        let mut fields: ImplBlock =
            ImplBlock::from(self.form_ident(context, Form::Buf)).with_comment(" Fields");
        for field in context.fields() {
            let is_source: bool = self.is_buf_source_setter(field);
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
            fields.add_function(match field.layout() {
                FieldLayout::Tail { .. } => self.gen_buf_tail_setter(context, field, signature),
                FieldLayout::Bytes { .. } | FieldLayout::Bit { .. } => {
                    self.gen_buf_header_setter(field, signature)
                }
            });
            if is_source && field.is_optional() {
                fields.add_function(self.gen_buf_tail_clear(field));
            }
        }
        for setter in self.gen_buf_element_setters(context) {
            fields.add_function(setter);
        }
        fields
    }

    /// Generates the setter of the `field` in the header, with the `signature`.
    fn gen_buf_header_setter(&self, field: &StructFieldContext, signature: Signature) -> Function {
        let setter: Function = Function::from(signature)
            .with_comment(format!(" Sets the `{}` field.", field.name()))
            .with_access(Access::Public)
            .with_semi(format!("self.as_mut().{}(value)", self.setter_ident(field)));
        self.with_deprecated(setter, field.is_deprecated())
    }

    /// Generates the setter of the `field` in the tail, with the `signature`.
    fn gen_buf_tail_setter(
        &self,
        context: &StructContext,
        field: &StructFieldContext,
        signature: Signature,
    ) -> Function {
        let mut function: Function = self.gen_fallible_setter(context, field, signature);
        match field.presence() {
            FieldPresence::Bit { offset, bit } => {
                self.add_unsafe_run(&mut function, |io: &str| {
                    let presence: String = if self.is_buf_source_setter(field) {
                        format!("{io}::encode_bool_bit_unchecked(true, &mut self.bytes, {offset}, {bit})")
                    } else {
                        self.presence_bit_write("&mut self.bytes", "value", io, offset, bit)
                    };
                    vec![format!("{}?", self.tail_set_call(field, io)), presence]
                });
                function.add_empty_line();
                function.add_literal("Ok(())");
            }
            FieldPresence::Required | FieldPresence::Zero | FieldPresence::Empty => {
                function.add_literal(format!(
                    "unsafe {{ {} }}",
                    self.tail_set_call(field, Self::SUPPORT)
                ));
            }
        }
        function
    }

    /// Gets the unsafe call that sets the tail entry of the `field` to the `value`.
    ///
    /// # Note
    /// - The `io` is the path of the `support` module of the runtime.
    /// - An absent value is an empty entry.
    /// - A field in the header has no entry, so its call is empty.
    fn tail_set_call(&self, field: &StructFieldContext, io: &str) -> String {
        let FieldLayout::Tail { ends, count, index } = field.layout() else {
            return String::default();
        };
        let source: String = self.source_expression(field, "value");
        let value: String = if field.is_optional() && !self.is_buf_source_setter(field) {
            source
        } else {
            format!("Some({source})")
        };
        format!(
            "{io}::set_tail_value_unchecked(&mut self.bytes, {ends}, {count}, {index}, {value})"
        )
    }

    /// Checks if the buf setter of the `field` takes any source of its value.
    ///
    /// # Note
    /// - A field in the header is set in place, so it is set from its native value.
    fn is_buf_source_setter(&self, field: &StructFieldContext) -> bool {
        self.is_source_setter(field) && matches!(field.layout(), FieldLayout::Tail { .. })
    }

    /// Generates the function that clears the optional `field` in the tail.
    ///
    /// # Note
    /// - The entry of the field is emptied, & its presence bit is cleared if it has one.
    fn gen_buf_tail_clear(&self, field: &StructFieldContext) -> Function {
        self.gen_clear_function(field, |io: &str| {
            let mut statements: Vec<String> = Vec::default();
            if let FieldLayout::Tail { ends, count, index } = field.layout() {
                statements.push(format!(
                    "{io}::clear_tail_unchecked(&mut self.bytes, {ends}, {count}, {index})"
                ));
            }
            if let FieldPresence::Bit { offset, bit } = field.presence() {
                statements.push(format!(
                    "{io}::encode_bool_bit_unchecked(false, &mut self.bytes, {offset}, {bit})"
                ));
            }
            statements
        })
    }
}
