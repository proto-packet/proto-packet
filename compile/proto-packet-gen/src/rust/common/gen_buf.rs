use crate::rust::{FieldKind, Form, RustGenerator, TypeDecContext, TypedField};
use code_gen::WithStatements;
use code_gen::rust::{
    Access, Function, ImplBlock, Receiver, Signature, Struct as RustStruct,
    StructField as RustField, Var, WithAccess, WithAttributes, WithComments, WithFnGenerics,
    WithFunctions, WithReceiver, WithResult, WithStructFields, WithTypeDecs, WithVarParams,
};

impl RustGenerator {
    //! Constants

    /// The type of the bytes of a buf.
    const BUF_BYTES: &str = "Vec<u8>";
}

impl RustGenerator {
    //! Bufs

    /// Generates the declaration.
    pub(crate) fn gen_buf_dec<C>(&self, context: &C) -> RustStruct
    where
        C: TypeDecContext,
    {
        let native: String = self.form_ident(context, Form::Native);
        let mut dec: RustStruct = RustStruct::from(self.form_ident(context, Form::Buf))
            .with_comment(format!(" An owned encoded [{native}](super::{native})."))
            .with_field(RustField::from(("bytes", Self::BUF_BYTES)));
        self.add_type_attributes(
            &mut dec,
            context.is_deprecated(),
            &["Clone", "Eq", "PartialEq", "Hash", "Debug"],
        );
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

    /// Generates the conversion from a variable-size native type.
    pub(crate) fn gen_buf_try_from<C>(&self, context: &C) -> ImplBlock
    where
        C: TypeDecContext,
    {
        let native: String = self.form_ident(context, Form::Native);
        let signature: Signature = Signature::from("try_from")
            .with_param(Var::from(("value", format!("&super::{native}"))))
            .with_result("Result<Self, Self::Error>");
        let try_from: Function =
            Function::from(signature).with_literal("Ok(Self { bytes: value.encode_to_vec()? })");
        ImplBlock::from(self.form_ident(context, Form::Buf))
            .with_for_trait(format!("TryFrom<&super::{native}>").as_str())
            .with_type_dec(Var::from(("Error", Self::ERROR)))
            .with_function(try_from)
    }

    /// Generates the equality of the buf and the native type.
    pub(crate) fn gen_buf_eq_native<C>(&self, context: &C) -> ImplBlock
    where
        C: TypeDecContext,
    {
        let native: String = format!("super::{}", self.form_ident(context, Form::Native));
        let buf: String = self.form_ident(context, Form::Buf);
        self.gen_partial_eq(buf, native.as_str(), "other", "other == self")
    }

    /// Generates the equality of the buf and the ref.
    pub(crate) fn gen_buf_eq_ref<C>(&self, context: &C) -> ImplBlock
    where
        C: TypeDecContext,
    {
        let ref_type: String = format!("super::{}<'_>", self.form_ident(context, Form::Ref));
        let buf: String = self.form_ident(context, Form::Buf);
        self.gen_partial_eq(
            buf,
            ref_type.as_str(),
            "other",
            "self.bytes == other.as_bytes()",
        )
    }

    /// Generates the impl block with the conversions.
    pub(crate) fn gen_buf_conversions<C>(&self, context: &C) -> ImplBlock
    where
        C: TypeDecContext,
    {
        let mut conversions: ImplBlock = ImplBlock::from(self.form_ident(context, Form::Buf))
            .with_comment(" Conversions")
            .with_function(self.gen_buf_as_ref(context));
        if context.forms().contains(&Form::Mut) {
            conversions.add_function(self.gen_buf_as_mut(context));
        }
        conversions
            .with_function(self.gen_buf_as_bytes())
            .with_function(self.gen_buf_into_bytes())
    }

    /// Generates the function that gets the ref of the bytes of a buf.
    fn gen_buf_as_ref<C>(&self, context: &C) -> Function
    where
        C: TypeDecContext,
    {
        let ref_ident: String = self.form_ident(context, Form::Ref);
        let signature: Signature = Signature::from("as_ref")
            .with_receiver(Receiver::Borrowed)
            .with_result(format!("super::{ref_ident}<'_>"));
        Function::from(signature)
            .with_comment(" Gets the ref of the bytes.")
            .with_attribute("inline")
            .with_access(Access::Public)
            .with_literal(format!(
                "unsafe {{ super::{ref_ident}::new_unchecked(&self.bytes) }}"
            ))
    }

    /// Generates the function that gets the mut of the bytes of a buf.
    fn gen_buf_as_mut<C>(&self, context: &C) -> Function
    where
        C: TypeDecContext,
    {
        let mut_ident: String = self.form_ident(context, Form::Mut);
        let signature: Signature = Signature::from("as_mut")
            .with_receiver(Receiver::BorrowedMut)
            .with_result(format!("super::{mut_ident}<'_>"));
        Function::from(signature)
            .with_comment(" Gets the mut of the bytes.")
            .with_attribute("inline")
            .with_access(Access::Public)
            .with_literal(format!(
                "unsafe {{ super::{mut_ident}::new_unchecked(&mut self.bytes) }}"
            ))
    }

    /// Generates the function that gets the encoded bytes of a buf.
    fn gen_buf_as_bytes(&self) -> Function {
        let signature: Signature = Signature::from("as_bytes")
            .with_receiver(Receiver::Borrowed)
            .with_result("&[u8]");
        Function::from(signature)
            .with_comment(" Gets the encoded bytes.")
            .with_attribute("must_use")
            .with_attribute("inline")
            .with_access(Access::Public)
            .with_literal("&self.bytes")
    }

    /// Generates the function that converts a buf into its encoded bytes.
    fn gen_buf_into_bytes(&self) -> Function {
        let signature: Signature = Signature::from("into_bytes")
            .with_receiver(Receiver::Owned)
            .with_result(Self::BUF_BYTES);
        Function::from(signature)
            .with_comment(" Converts the buf into its encoded bytes.")
            .with_attribute("must_use")
            .with_attribute("inline")
            .with_access(Access::Public)
            .with_literal("self.bytes")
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

    /// Checks if the buf setter of the `field` takes any source of its value.
    ///
    /// # Note
    /// - A struct, a message, a variant, a list, a set or a map is set from any form of it.
    /// - So it is set from borrowed data or a builder, without a native value.
    /// - Any other value is set from the value itself.
    pub(crate) fn is_source_setter<F>(&self, field: &F) -> bool
    where
        F: TypedField,
    {
        matches!(
            field.kind(),
            FieldKind::TypeDec { .. }
                | FieldKind::List { .. }
                | FieldKind::Set { .. }
                | FieldKind::Map { .. }
        )
    }

    /// Gets the signature of the buf setter with the `name` that takes any source of the `field`.
    pub(crate) fn source_setter_signature<F>(&self, name: String, field: &F) -> Signature
    where
        F: TypedField,
    {
        let bound: String = format!(
            "{}::Source<Native = {}> + ?Sized",
            Self::IO,
            field.value_type()
        );
        Signature::from(name)
            .with_receiver(Receiver::BorrowedMut)
            .with_generic(Var::from(("S", bound.as_str())))
            .with_param(Var::from(("value", "&S")))
    }

    /// Generates the function that clears the optional `field` of a buf with the `statements`.
    ///
    /// # Note
    /// - The `statements` fn makes the statements with the `support` path it is given.
    /// - A cleared field is absent, and the bytes after it move in place, so it can't fail.
    pub(crate) fn gen_clear_function<F, S>(&self, field: &F, statements: S) -> Function
    where
        F: TypedField,
        S: Fn(&str) -> Vec<String>,
    {
        let signature: Signature =
            Signature::from(self.clear_ident(field)).with_receiver(Receiver::BorrowedMut);
        let mut function: Function = Function::from(signature)
            .with_comment(format!(
                " Clears the `{}` {}, so it is absent.",
                field.name(),
                field.noun()
            ))
            .with_access(Access::Public);
        self.add_deprecated(&mut function, field.is_deprecated());
        self.add_unsafe_run(&mut function, statements);
        function
    }

    /// Generates the start of the fallible setter of the `field` of a buf, with the `signature`.
    ///
    /// # Note
    /// - A buf is a type that nothing holds, so a value that is set is a level below the first.
    /// - Only a value of a type that counts its levels can be too deep in a buf.
    pub(crate) fn gen_fallible_setter<C>(
        &self,
        context: &C,
        field: &C::Field,
        signature: Signature,
    ) -> Function
    where
        C: TypeDecContext,
    {
        let noun: &str = context.noun();
        let error: String = if self.is_nested_field(context, field) {
            format!(" Returns an error if the {noun} would be too large or have too many levels.")
        } else {
            format!(" Returns an error if the {noun} would be too large.")
        };
        let signature: Signature = signature.with_result(format!("Result<(), {}>", Self::ERROR));
        self.gen_setter(field, signature)
            .with_comment("")
            .with_comment(" # Errors")
            .with_comment(error)
    }

    /// Generates the start of the setter of the `field`, with the `signature`.
    pub(crate) fn gen_setter<F>(&self, field: &F, signature: Signature) -> Function
    where
        F: TypedField,
    {
        let setter: Function = Function::from(signature)
            .with_comment(format!(" Sets the `{}` {}.", field.name(), field.noun()))
            .with_access(Access::Public);
        self.with_deprecated(setter, field.is_deprecated())
    }

    /// Gets the signature of the setter of the `field` that takes what the native getter gives.
    pub(crate) fn value_setter_signature<F>(&self, field: &F) -> Signature
    where
        F: TypedField,
    {
        Signature::from(self.setter_ident(field))
            .with_receiver(Receiver::BorrowedMut)
            .with_param(Var::from((
                "value",
                self.field_getter_type(field, Form::Native, ""),
            )))
    }
}
