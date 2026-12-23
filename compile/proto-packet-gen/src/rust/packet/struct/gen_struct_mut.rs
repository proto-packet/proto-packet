use crate::FieldPresence;
use crate::rust::{Form, RustGenerator, StructContext, StructFieldContext, TypeDecContext};
use code_gen::rust::{
    Access, Function, ImplBlock, Receiver, RustType, Signature, Struct as RustStruct,
    StructField as RustField, WithAccess, WithAttributes, WithComments, WithFunctions,
    WithGenerics, WithReceiver, WithResult, WithStructFields,
};
use code_gen::{Block, WithStatements};

impl RustGenerator {
    //! Constants

    /// The type of the bytes of a mut.
    const MUT_BYTES: &str = "&'a mut [u8]";
}

impl RustGenerator {
    //! Struct Muts

    /// Generates the code of the mut form of the struct into the `block`.
    pub(crate) fn gen_struct_mut(&self, context: &StructContext, block: &mut Block) {
        block.add_statement(self.gen_mut_dec(context));
        block.add_empty_line();
        block.add_statement(self.gen_mut_construction(context));
        block.add_empty_line();
        block.add_statement(self.gen_mut_conversions(context));
        if context.has_header_fields() {
            block.add_empty_line();
            block.add_statement(self.gen_mut_fields(context));
        }
        block.add_empty_line();
        block.add_statement(self.gen_encoded_form_encoding(context, self.mut_type(context, "'_")));
        block.add_empty_line();
        block.add_statement(self.gen_encoded_form_source(context, self.mut_type(context, "'_")));
    }

    /// Gets the type of the mut with the `lifetime`.
    fn mut_type(&self, context: &StructContext, lifetime: &str) -> RustType {
        RustType::from(self.form_ident(context, Form::Mut)).with_generic(RustType::from(lifetime))
    }

    /// Generates the declaration.
    fn gen_mut_dec(&self, context: &StructContext) -> RustStruct {
        let native: String = self.form_ident(context, Form::Native);
        let mut dec: RustStruct = RustStruct::from(self.form_ident(context, Form::Mut))
            .with_comment(format!(
                " A view of an encoded [{native}](super::{native}) that can set its fields."
            ))
            .with_generic("'a")
            .with_field(RustField::from(("bytes", Self::MUT_BYTES)));
        self.add_type_attributes(&mut dec, context.is_deprecated(), &["Debug"]);
        dec
    }

    /// Generates the impl block with the constructors.
    fn gen_mut_construction(&self, context: &StructContext) -> ImplBlock {
        let ref_ident: String = self.form_ident(context, Form::Ref);
        let new: Function = self
            .gen_form_new("mut", Self::MUT_BYTES)
            .with_semi(format!("super::{ref_ident}::validate(bytes)?"))
            .with_literal("Ok(Self { bytes })");
        ImplBlock::from(self.mut_type(context, "'a"))
            .with_generic("'a")
            .with_comment(" Construction")
            .with_function(new)
            .with_function(self.gen_form_new_unchecked("mut", Self::MUT_BYTES))
    }

    /// Generates the impl block with the conversions.
    fn gen_mut_conversions(&self, context: &StructContext) -> ImplBlock {
        let ref_ident: String = self.form_ident(context, Form::Ref);

        let signature: Signature = Signature::from("as_ref")
            .with_receiver(Receiver::Borrowed)
            .with_result(format!("super::{ref_ident}<'_>"));
        let as_ref: Function = Function::from(signature)
            .with_comment(" Gets the ref of the bytes.")
            .with_attribute("inline")
            .with_access(Access::Public)
            .with_literal(format!(
                "unsafe {{ super::{ref_ident}::new_unchecked(self.bytes) }}"
            ));

        let signature: Signature = Signature::from("as_bytes")
            .with_receiver(Receiver::Borrowed)
            .with_result("&[u8]");
        let as_bytes: Function = Function::from(signature)
            .with_comment(" Gets the encoded bytes.")
            .with_attribute("must_use")
            .with_attribute("inline")
            .with_access(Access::Public)
            .with_literal("self.bytes");

        ImplBlock::from(self.mut_type(context, "'_"))
            .with_comment(" Conversions")
            .with_function(as_ref)
            .with_function(as_bytes)
    }

    /// Generates the impl block with the setters of the fields in the header.
    fn gen_mut_fields(&self, context: &StructContext) -> ImplBlock {
        let mut fields: ImplBlock =
            ImplBlock::from(self.mut_type(context, "'_")).with_comment(" Fields");
        for field in context.header_fields() {
            let mut setter: Function = self.gen_setter(field, self.value_setter_signature(field));
            self.add_unsafe_run(&mut setter, |support: &str| {
                self.setter_statements(field, "self.bytes", "value", support)
            });
            fields.add_function(setter);
        }
        for setter in self.gen_mut_element_setters(context) {
            fields.add_function(setter);
        }
        fields
    }

    /// Gets the unsafe calls that set the `field` in the header of the `bytes` to the `value`.
    ///
    /// # Note
    /// - The `value` is what the getter of the field returns.
    /// - The `support` is the path of the runtime `support` module.
    /// - An absent field is set to zeros, and its presence bit is set too if it has one.
    /// - A field in the tail has no calls, since it can't be set in place.
    fn setter_statements(
        &self,
        field: &StructFieldContext,
        bytes: &str,
        value: &str,
        support: &str,
    ) -> Vec<String> {
        let mut statements: Vec<String> = Vec::default();
        if let Some(encode) = self.encode_field_statement(field, bytes, value, support) {
            statements.push(encode);
            if let FieldPresence::Bit { offset, bit } = field.presence() {
                statements.push(self.presence_bit_write(bytes, value, support, offset, bit));
            }
        }
        statements
    }
}
