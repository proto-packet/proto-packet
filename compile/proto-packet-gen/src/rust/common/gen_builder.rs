use crate::rust::{Form, RustGenerator, TypeDecContext, TypedField};
use code_gen::WithStatements;
use code_gen::rust::{
    Function, ImplBlock, Receiver, Signature, Var, WithAttributes, WithComments, WithFunctions,
    WithReceiver, WithResult, WithTypeDecs, WithUnsafeFlag, WithVarParams,
};

impl RustGenerator {
    //! Constants

    /// The attribute of a function that is always inlined.
    const INLINE_ALWAYS: &str = "inline(always)";
}

impl RustGenerator {
    //! Builders

    /// Gets the type of the builder with the `lifetime`. (ex: `PointBuilder<'a>`)
    ///
    /// # Note
    /// - A builder that doesn't borrow has no lifetime.
    fn builder_form_type<C>(&self, context: &C, lifetime: &str) -> String
    where
        C: TypeDecContext,
    {
        let ident: String = self.form_ident(context, Form::Builder);
        if context.is_builder_borrowed() {
            format!("{ident}<{lifetime}>")
        } else {
            ident
        }
    }

    /// Gets the type of the `field` in a builder, in an `Option` if `is_optional`.
    pub(crate) fn builder_field_type<F>(&self, field: &F, is_optional: bool) -> String
    where
        F: TypedField,
    {
        if is_optional {
            format!("Option<{}>", field.builder_type())
        } else {
            field.builder_type().to_string()
        }
    }

    /// Generates the impl block with the encoding of the builder.
    ///
    /// # Note
    /// - Every function of the block is always inlined.
    /// - Inlined, a builder made where it is encoded is folded into its encoding.
    /// - A field that an inlined message builder isn't given then costs nothing.
    pub(crate) fn gen_builder_encoding<C>(
        &self,
        context: &C,
        encoded_len: Function,
        encode_unchecked: Function,
    ) -> ImplBlock
    where
        C: TypeDecContext,
    {
        let builder: String = self.builder_form_type(context, "'_");
        ImplBlock::from(builder.as_str())
            .with_comment(" Encoding")
            .with_function(encoded_len.with_attribute(Self::INLINE_ALWAYS))
            .with_function(
                self.gen_encode_to_slice("builder")
                    .with_attribute(Self::INLINE_ALWAYS),
            )
            .with_function(self.gen_encode_to_vec("builder").with_attribute("inline"))
            .with_function(encode_unchecked.with_attribute(Self::INLINE_ALWAYS))
    }

    /// Generates the `Source` impl of the builder.
    ///
    /// # Note
    /// - A source lets a builder be a field, an element or a case of another builder.
    /// - A builder is written as its native type, so a list of builders is a list of natives.
    /// - The builder of a type that counts its levels gets its length with `len_nested`.
    pub(crate) fn gen_builder_source<C>(
        &self,
        context: &C,
        len_nested: Option<Function>,
    ) -> ImplBlock
    where
        C: TypeDecContext,
    {
        let native: String = self.form_ident(context, Form::Native);
        let mut source: ImplBlock = ImplBlock::from(self.builder_form_type(context, "'_"))
            .with_unsafe(true)
            .with_for_trait(format!("{}::Source", Self::IO).as_str())
            .with_type_dec(Var::from(("Native", format!("super::{native}"))));
        source.add_function(self.builder_source_len());
        if let Some(len_nested) = len_nested {
            source.add_function(len_nested.with_attribute("inline"));
        }
        source.with_function(self.builder_encode_source_unchecked())
    }

    /// Generates the `source_len` function of the builder.
    fn builder_source_len(&self) -> Function {
        Function::from(
            Signature::from("source_len")
                .with_receiver(Receiver::Borrowed)
                .with_result(format!("Result<usize, {}>", Self::ERROR)),
        )
        .with_attribute("inline")
        .with_literal("self.encoded_len()")
    }

    /// Generates the `encode_source_unchecked` function of the builder.
    fn builder_encode_source_unchecked(&self) -> Function {
        Function::from(
            Signature::from("encode_source_unchecked")
                .with_unsafe(true)
                .with_receiver(Receiver::Borrowed)
                .with_param(Var::from(("target", "&mut [u8]")))
                .with_result("usize"),
        )
        .with_attribute("inline")
        .with_literal("unsafe { self.encode_to_slice_unchecked(target) }")
    }
}
