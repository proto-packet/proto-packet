use crate::rust::{Form, RustGenerator, TypeDecContext, TypedField};
use code_gen::rust::{
    ConstInit, Function, ImplBlock, Receiver, Signature, Var, WithAttributes, WithComments,
    WithFunctions, WithReceiver, WithResult, WithUnsafeFlag, WithVarParams,
};
use code_gen::{Literal, WithStatements};

impl RustGenerator {
    //! Constants

    /// The attribute of a function that is always inlined.
    const INLINE_ALWAYS: &str = "inline(always)";

    /// The constants of the `Element` trait of the runtime that a source of a builder copies.
    const SOURCE_CONSTANTS: [(&str, &str); 3] = [
        ("SIZE", "Option<usize>"),
        ("LEVELS", "Option<usize>"),
        ("IS_NEVER_ZERO", "bool"),
    ];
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
            .with_function(encode_unchecked.with_attribute(Self::INLINE_ALWAYS))
    }

    /// Generates the `Source` impls of the builder & of a borrow of the builder.
    ///
    /// # Note
    /// - A source lets a builder be a field, an element or a case of another builder.
    /// - A builder has the size & the levels of its type.
    /// - A list of builders is stored like the list of the native values.
    /// - The builder of a type that counts its levels gets its length with `len_nested`.
    /// - A borrow of the builder calls the `len_nested` function of the builder.
    pub(crate) fn gen_builder_sources<C>(
        &self,
        context: &C,
        len_nested: Option<Function>,
    ) -> [ImplBlock; 2]
    where
        C: TypeDecContext,
    {
        let native: String = self.form_ident(context, Form::Native);
        let builder: String = self.builder_form_type(context, "'_");
        let borrow_len_nested: Option<Function> = len_nested.is_some().then(|| {
            Function::from(self.len_nested_signature(Self::SOURCE_LEN_NESTED)).with_literal(
                format!(
                    "{}::Source::{}(*self, levels)",
                    Self::BUILD,
                    Self::SOURCE_LEN_NESTED
                ),
            )
        });
        [
            self.gen_builder_source(native.as_str(), builder.clone(), "self", len_nested),
            self.gen_builder_source(
                native.as_str(),
                format!("&{builder}"),
                "(*self)",
                borrow_len_nested,
            ),
        ]
    }

    /// Generates the `Source` impl of the `target` type.
    ///
    /// # Note
    /// - The `target` is the builder of the `native` type or a borrow of the builder.
    /// - The `receiver` expression is the builder.
    /// - The `len_nested` function gets the length of a type that counts its levels.
    fn gen_builder_source(
        &self,
        native: &str,
        target: String,
        receiver: &str,
        len_nested: Option<Function>,
    ) -> ImplBlock {
        let mut source: ImplBlock =
            ImplBlock::from(target).with_for_trait(format!("{}::Source", Self::BUILD).as_str());
        for (name, rust_type) in Self::SOURCE_CONSTANTS {
            source.add_constant(ConstInit::from((
                Var::from((name, rust_type)),
                Literal::from(format!(
                    "<super::{native} as {}::Element>::{name}",
                    Self::IO
                )),
            )));
        }
        source.add_function(self.source_len(receiver));
        if let Some(len_nested) = len_nested {
            source.add_function(len_nested.with_attribute("inline"));
        }
        source.with_function(self.encode_source_unchecked(receiver))
    }

    /// Generates the `source_len` function of a source with the builder `receiver`.
    fn source_len(&self, receiver: &str) -> Function {
        Function::from(
            Signature::from("source_len")
                .with_receiver(Receiver::Borrowed)
                .with_result(format!("Result<usize, {}>", Self::DECODE_ERROR)),
        )
        .with_attribute("inline")
        .with_literal(format!("{receiver}.encoded_len()"))
    }

    /// Generates the `encode_source_unchecked` function of a source with the builder `receiver`.
    fn encode_source_unchecked(&self, receiver: &str) -> Function {
        Function::from(
            Signature::from("encode_source_unchecked")
                .with_unsafe(true)
                .with_receiver(Receiver::Borrowed)
                .with_param(Var::from(("target", "&mut [u8]")))
                .with_result("usize"),
        )
        .with_attribute("inline")
        .with_literal(format!(
            "unsafe {{ {receiver}.encode_to_slice_unchecked(target) }}"
        ))
    }
}
