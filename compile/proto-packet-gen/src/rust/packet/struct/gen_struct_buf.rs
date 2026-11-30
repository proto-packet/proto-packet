use crate::rust::{
    FieldKind, Form, RustGenerator, StructContext, StructFieldContext, TypeDecContext, TypedField,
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

    /// Generates the conversion from the native struct, which encodes it.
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
    /// - A field in the tail replaces its entry, which can change the size of the struct.
    /// - The setter of a field in the tail takes a borrowed value & can fail.
    /// - An optional field in the tail has an empty entry when it is absent.
    /// - The presence bit of an optional field in the tail is set after its entry is.
    /// - A buf is a struct that nothing holds, so a value that is set is a level below the first.
    /// - Only a value of a struct that counts its levels can be too deep in a buf.
    fn gen_buf_fields(&self, context: &StructContext) -> ImplBlock {
        let mut fields: ImplBlock =
            ImplBlock::from(self.form_ident(context, Form::Buf)).with_comment(" Fields");
        for field in context.fields() {
            let name: &str = field.name();
            let setter: String = self.setter_ident(field);
            let signature: Signature = Signature::from(setter.as_str())
                .with_receiver(Receiver::BorrowedMut)
                .with_param(Var::from((
                    "value",
                    self.field_getter_type(field, Form::Native, ""),
                )));
            let function: Function = match self.tail_set_expression(field) {
                Some(set) => {
                    let mut function: Function = Function::from(
                        signature.with_result(format!("Result<(), {}>", Self::DECODE_ERROR)),
                    )
                    .with_comment(format!(" Sets the `{name}` field."))
                    .with_comment("")
                    .with_comment(" # Errors")
                    .with_comment(if self.is_nested_field(context, field) {
                        " Returns an error if the struct would be too large or have too many levels."
                    } else {
                        " Returns an error if the struct would be too large."
                    })
                    .with_access(Access::Public);
                    match field.presence() {
                        FieldPresence::Bit { offset, bit } => {
                            function.add_semi(format!("{set}?"));
                            function.add_semi(format!(
                                "unsafe {{ {}::encode_bool_bit_unchecked(value.is_some(), &mut self.bytes, {offset}, {bit}) }}",
                                Self::IO
                            ));
                            function.add_literal("Ok(())");
                        }
                        FieldPresence::Required | FieldPresence::Zero | FieldPresence::Empty => {
                            function.add_literal(set);
                        }
                    }
                    function
                }
                None => Function::from(signature)
                    .with_comment(format!(" Sets the `{name}` field."))
                    .with_access(Access::Public)
                    .with_semi(format!("self.as_mut().{setter}(value)")),
            };
            fields.add_function(function);
        }
        for setter in self.gen_buf_element_setters(context) {
            fields.add_function(setter);
        }
        fields
    }

    /// Gets the expression that sets the tail entry of the `field` to the `value`.
    ///
    /// # Note
    /// - An optional value is set like a struct, through its `Element` impl.
    /// - An absent string or list is an empty entry.
    fn tail_set_expression(&self, field: &StructFieldContext) -> Option<String> {
        let FieldLayout::Tail { ends, count, index } = field.layout() else {
            return None;
        };
        let value: String = match field.kind() {
            FieldKind::Struct { .. }
            | FieldKind::Map { .. }
            | FieldKind::Array { .. }
            | FieldKind::Element { .. } => self.field_some_expression(field, "value"),
            _ => self.field_stored_expression(field, "value"),
        };
        let io_name: &str = match field.kind() {
            FieldKind::Element { .. } => "struct",
            _ => self.io_name(field),
        };
        Some(format!(
            "unsafe {{ {}::set_{io_name}_unchecked(&mut self.bytes, {ends}, {count}, {index}, {value}) }}",
            Self::IO
        ))
    }
}
