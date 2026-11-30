use crate::rust::{
    FieldContext, FieldKind, Form, RustGenerator, StructContext, TypeDecContext, TypedField,
};
use crate::{FieldLayout, FieldPresence};
use code_gen::rust::{
    Access, Function, ImplBlock, Receiver, Signature, Struct as RustStruct,
    StructField as RustField, Var, WithAccess, WithAttributes, WithComments, WithDerives,
    WithFunctions, WithReceiver, WithResult, WithStructFields, WithTypeDecs, WithVarParams,
};
use code_gen::{Block, WithStatements};

impl RustGenerator {
    //! Constants

    /// The type of the bytes of a buf.
    const BUF_BYTES: &str = "Vec<u8>";
}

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

    /// Generates the declaration.
    pub(crate) fn gen_buf_dec<C>(&self, context: &C) -> RustStruct
    where
        C: TypeDecContext,
    {
        let native: String = self.form_ident(context, Form::Native);
        let mut dec: RustStruct = RustStruct::from(self.form_ident(context, Form::Buf))
            .with_comment(format!(" An owned encoded [{native}](super::{native})."))
            .with_field(RustField::from(("bytes", Self::BUF_BYTES)));
        for derive in ["Clone", "Eq", "PartialEq", "Hash", "Debug"] {
            dec.add_derive(derive);
        }
        dec.set_access(Access::Public);
        dec
    }

    /// Generates the impl block with the constructors.
    pub(crate) fn gen_buf_construction<C>(&self, context: &C) -> ImplBlock
    where
        C: TypeDecContext,
    {
        let ref_ident: String = self.form_ident(context, Form::Ref);
        let new: Function = self
            .gen_form_new("buf", Self::BUF_BYTES)
            .with_semi(format!("super::{ref_ident}::validate(&bytes)?"))
            .with_literal("Ok(Self { bytes })");
        ImplBlock::from(self.form_ident(context, Form::Buf))
            .with_comment(" Construction")
            .with_function(new)
            .with_function(self.gen_form_new_unchecked("buf", Self::BUF_BYTES))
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

    /// Generates the conversion from a variable-size native type.
    pub(crate) fn gen_buf_try_from<C>(&self, context: &C) -> ImplBlock
    where
        C: TypeDecContext,
    {
        let native: String = self.form_ident(context, Form::Native);
        let signature: Signature = Signature::from("try_from")
            .with_param(Var::from(("value", format!("&super::{native}"))))
            .with_result("Result<Self, Self::Error>");
        let try_from: Function = Function::from(signature)
            .with_semi("let mut bytes: Vec<u8> = vec![0; value.encoded_len()?]")
            .with_semi("unsafe { value.encode_to_slice_unchecked(&mut bytes) }")
            .with_literal("Ok(Self { bytes })");
        ImplBlock::from(self.form_ident(context, Form::Buf))
            .with_for_trait(format!("TryFrom<&super::{native}>").as_str())
            .with_type_dec(Var::from(("Error", Self::DECODE_ERROR)))
            .with_function(try_from)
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

    /// Generates the equality of the buf & the native type.
    pub(crate) fn gen_buf_eq_native<C>(&self, context: &C) -> ImplBlock
    where
        C: TypeDecContext,
    {
        let native: String = self.form_ident(context, Form::Native);
        let signature: Signature = Signature::from("eq")
            .with_receiver(Receiver::Borrowed)
            .with_param(Var::from(("other", format!("&super::{native}"))))
            .with_result("bool");
        ImplBlock::from(self.form_ident(context, Form::Buf))
            .with_for_trait(format!("PartialEq<super::{native}>").as_str())
            .with_function(Function::from(signature).with_literal("other == self"))
    }

    /// Generates the equality of the buf & the ref.
    pub(crate) fn gen_buf_eq_ref<C>(&self, context: &C) -> ImplBlock
    where
        C: TypeDecContext,
    {
        let ref_ident: String = self.form_ident(context, Form::Ref);
        let signature: Signature = Signature::from("eq")
            .with_receiver(Receiver::Borrowed)
            .with_param(Var::from(("other", format!("&super::{ref_ident}<'_>"))))
            .with_result("bool");
        ImplBlock::from(self.form_ident(context, Form::Buf))
            .with_for_trait(format!("PartialEq<super::{ref_ident}<'_>>").as_str())
            .with_function(Function::from(signature).with_literal("self.bytes == other.as_bytes()"))
    }

    /// Generates the impl block with the conversions.
    pub(crate) fn gen_buf_conversions<C>(&self, context: &C) -> ImplBlock
    where
        C: TypeDecContext,
    {
        let ref_ident: String = self.form_ident(context, Form::Ref);
        let mut conversions: ImplBlock =
            ImplBlock::from(self.form_ident(context, Form::Buf)).with_comment(" Conversions");

        let signature: Signature = Signature::from("as_ref")
            .with_receiver(Receiver::Borrowed)
            .with_result(format!("super::{ref_ident}<'_>"));
        let as_ref: Function = Function::from(signature)
            .with_comment(" Gets the ref of the bytes.")
            .with_attribute("must_use")
            .with_access(Access::Public)
            .with_literal(format!(
                "unsafe {{ super::{ref_ident}::new_unchecked(&self.bytes) }}"
            ));

        conversions.add_function(as_ref);
        if context.forms().contains(&Form::Mut) {
            let mut_ident: String = self.form_ident(context, Form::Mut);
            let signature: Signature = Signature::from("as_mut")
                .with_receiver(Receiver::BorrowedMut)
                .with_result(format!("super::{mut_ident}<'_>"));
            conversions.add_function(
                Function::from(signature)
                    .with_comment(" Gets the mut of the bytes.")
                    .with_attribute("must_use")
                    .with_access(Access::Public)
                    .with_literal(format!(
                        "unsafe {{ super::{mut_ident}::new_unchecked(&mut self.bytes) }}"
                    )),
            );
        }

        let signature: Signature = Signature::from("as_bytes")
            .with_receiver(Receiver::Borrowed)
            .with_result("&[u8]");
        let as_bytes: Function = Function::from(signature)
            .with_comment(" Gets the encoded bytes.")
            .with_attribute("must_use")
            .with_access(Access::Public)
            .with_literal("&self.bytes");

        let signature: Signature = Signature::from("into_bytes")
            .with_receiver(Receiver::Owned)
            .with_result(Self::BUF_BYTES);
        let into_bytes: Function = Function::from(signature)
            .with_comment(" Converts the buf into its encoded bytes.")
            .with_attribute("must_use")
            .with_access(Access::Public)
            .with_literal("self.bytes");

        conversions
            .with_function(as_bytes)
            .with_function(into_bytes)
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
    fn tail_set_expression(&self, field: &FieldContext) -> Option<String> {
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

    /// Generates the impl block with the decoding.
    pub(crate) fn gen_buf_decoding<C>(&self, context: &C) -> ImplBlock
    where
        C: TypeDecContext,
    {
        let native: String = self.form_ident(context, Form::Native);
        let signature: Signature = Signature::from("decode")
            .with_receiver(Receiver::Borrowed)
            .with_result(format!("super::{native}"));
        let decode: Function = Function::from(signature)
            .with_comment(format!(" Decodes the [{native}](super::{native})."))
            .with_access(Access::Public)
            .with_literal("self.as_ref().decode()");
        ImplBlock::from(self.form_ident(context, Form::Buf))
            .with_comment(" Decoding")
            .with_function(
                self.gen_decode_from_slice("buf", "Self::new(bytes.to_vec())".to_string()),
            )
            .with_function(decode)
    }
}
