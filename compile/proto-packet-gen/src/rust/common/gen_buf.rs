use crate::rust::{FieldKind, Form, RustGenerator, TypeDecContext, TypedField};
use code_gen::WithStatements;
use code_gen::rust::{
    Access, Function, ImplBlock, Receiver, Signature, Struct as RustStruct,
    StructField as RustField, Var, WithAccess, WithAttributes, WithComments, WithDerives,
    WithFnGenerics, WithFunctions, WithReceiver, WithResult, WithStructFields, WithTypeDecs,
    WithVarParams,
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
        dec.add_attribute("must_use");
        self.add_deprecated(&mut dec, context.is_deprecated());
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
    /// - The `statements` fn makes the statements with the path of the `support` module it is given.
    /// - A cleared field is absent, & the bytes after it move in place, so it can't fail.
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

    /// Generates the start of the setter of the `field` of a buf that can fail, with the `signature`.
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
        let setter: Function =
            Function::from(signature.with_result(format!("Result<(), {}>", Self::ERROR)))
                .with_comment(format!(" Sets the `{}` {}.", field.name(), field.noun()))
                .with_comment("")
                .with_comment(" # Errors")
                .with_comment(error)
                .with_access(Access::Public);
        self.with_deprecated(setter, field.is_deprecated())
    }
}
