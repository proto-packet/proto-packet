use crate::rust::{Form, RustGenerator, TypeDecContext};
use code_gen::WithStatements;
use code_gen::rust::{
    Access, Function, ImplBlock, Receiver, RustType, Signature, Struct as RustStruct,
    StructField as RustField, Var, WithAccess, WithAttributes, WithComments, WithDerives,
    WithFunctions, WithGenerics, WithReceiver, WithResult, WithStructFields, WithVarParams,
};

impl RustGenerator {
    //! Constants

    /// The type of the bytes of a ref.
    const REF_BYTES: &str = "&'a [u8]";
}

impl RustGenerator {
    //! Refs

    /// Gets the type of the ref with the `lifetime`.
    pub(crate) fn ref_type<C>(&self, context: &C, lifetime: &str) -> RustType
    where
        C: TypeDecContext,
    {
        RustType::from(self.form_ident(context, Form::Ref)).with_generic(RustType::from(lifetime))
    }

    /// Generates the declaration.
    pub(crate) fn gen_ref_dec<C>(&self, context: &C) -> RustStruct
    where
        C: TypeDecContext,
    {
        let native: String = self.form_ident(context, Form::Native);
        let mut dec: RustStruct = RustStruct::from(self.form_ident(context, Form::Ref))
            .with_comment(format!(
                " A read-only view of an encoded [{native}](super::{native})."
            ))
            .with_generic("'a")
            .with_field(RustField::from(("bytes", Self::REF_BYTES)));
        dec.add_attribute("must_use");
        self.add_deprecated(&mut dec, context.is_deprecated());
        for derive in ["Copy", "Clone", "Eq", "PartialEq", "Hash", "Debug"] {
            dec.add_derive(derive);
        }
        dec.set_access(Access::Public);
        dec
    }

    /// Generates the start of the function of a ref that validates its bytes.
    ///
    /// # Note
    /// - A type that counts its levels validates in `validate_nested`, with the levels left.
    /// - A struct, a message or a variant needs one of the levels, & each value in it has one less.
    /// - Any other type validates in `validate`, since its values fit wherever its type does.
    /// - The `support` module is imported when the validation `uses_io` for more than its levels.
    pub(crate) fn gen_ref_validate<C>(&self, context: &C, uses_io: bool) -> Function
    where
        C: TypeDecContext,
    {
        let io: &str = if uses_io {
            Self::SUPPORT_LOCAL
        } else {
            Self::SUPPORT
        };
        let is_counted: bool = context.levels().is_counted();
        let mut validate: Function = if is_counted {
            self.gen_ref_validate_nested_start(context.noun())
        } else {
            self.gen_ref_validate_start()
        };
        if uses_io {
            self.add_support_import(&mut validate);
        }
        if is_counted {
            validate.add_semi(format!("{io}::check_nested_levels(levels, 1)?"));
        }
        validate
    }

    /// Generates the start of the `validate_nested` function of a ref of a `noun`.
    fn gen_ref_validate_nested_start(&self, noun: &str) -> Function {
        Function::from(
            Signature::from("validate_nested")
                .with_param(Var::from(("bytes", "&[u8]")))
                .with_param(Var::from(("levels", "usize")))
                .with_result(format!("Result<(), {}>", Self::ERROR)),
        )
        .with_comment(format!(
            " Validates the `bytes`, with the `levels` that are left for the {noun}."
        ))
        .with_comment("")
        .with_comment(" # Errors")
        .with_comment(" Returns an error if the `bytes` are not a valid encoding.")
        .with_comment(format!(
            " Returns an error if the {noun} needs more than the `levels`."
        ))
        .with_access(Access::Public)
    }

    /// Generates the start of the `validate` function of a ref.
    fn gen_ref_validate_start(&self) -> Function {
        Function::from(
            Signature::from("validate")
                .with_param(Var::from(("bytes", "&[u8]")))
                .with_result(format!("Result<(), {}>", Self::ERROR)),
        )
        .with_comment(" Validates the `bytes`.")
        .with_comment("")
        .with_comment(" # Errors")
        .with_comment(" Returns an error if the `bytes` are not a valid encoding.")
        .with_access(Access::Public)
    }

    /// Generates the impl block with the validation of a ref, from the `validate` function.
    ///
    /// # Note
    /// - The `validate` function is started by [RustGenerator::gen_ref_validate].
    /// - A type that counts its levels also has `validate`, for a value that nothing holds.
    /// - A value that nothing holds has every level left.
    pub(crate) fn gen_ref_validation_block<C>(&self, context: &C, validate: Function) -> ImplBlock
    where
        C: TypeDecContext,
    {
        let mut validation: ImplBlock =
            ImplBlock::from(self.ref_type(context, "'_")).with_comment(" Validation");
        if context.levels().is_counted() {
            validation.add_function(self.gen_ref_validate_start().with_literal(format!(
                "Self::validate_nested(bytes, {}::MAX_NESTED_LEVELS)",
                Self::IO
            )));
        }
        validation.with_function(validate)
    }

    /// Generates the impl block with the constructors.
    pub(crate) fn gen_ref_construction<C>(&self, context: &C) -> ImplBlock
    where
        C: TypeDecContext,
    {
        let new: Function = self
            .gen_form_new("ref", Self::REF_BYTES)
            .with_semi("Self::validate(bytes)?")
            .with_literal("Ok(Self { bytes })");
        ImplBlock::from(self.ref_type(context, "'a"))
            .with_generic("'a")
            .with_comment(" Construction")
            .with_function(new)
            .with_function(self.gen_form_new_unchecked("ref", Self::REF_BYTES))
    }

    /// Generates the equality of the ref & the native type.
    pub(crate) fn gen_ref_eq_native<C>(&self, context: &C) -> ImplBlock
    where
        C: TypeDecContext,
    {
        let native: String = self.form_ident(context, Form::Native);
        let signature: Signature = Signature::from("eq")
            .with_receiver(Receiver::Borrowed)
            .with_param(Var::from(("other", format!("&super::{native}"))))
            .with_result("bool");
        ImplBlock::from(self.ref_type(context, "'_"))
            .with_for_trait(format!("PartialEq<super::{native}>").as_str())
            .with_function(Function::from(signature).with_literal("other == self"))
    }

    /// Generates the equality of the ref & the buf.
    pub(crate) fn gen_ref_eq_buf<C>(&self, context: &C) -> ImplBlock
    where
        C: TypeDecContext,
    {
        let buf: String = self.form_ident(context, Form::Buf);
        let signature: Signature = Signature::from("eq")
            .with_receiver(Receiver::Borrowed)
            .with_param(Var::from(("other", format!("&super::{buf}"))))
            .with_result("bool");
        ImplBlock::from(self.ref_type(context, "'_"))
            .with_for_trait(format!("PartialEq<super::{buf}>").as_str())
            .with_function(Function::from(signature).with_literal("self.bytes == other.as_bytes()"))
    }

    /// Generates the impl block with the conversions.
    pub(crate) fn gen_ref_conversions<C>(&self, context: &C) -> ImplBlock
    where
        C: TypeDecContext,
    {
        let signature: Signature = Signature::from("as_bytes")
            .with_receiver(Receiver::Borrowed)
            .with_result(Self::REF_BYTES);
        let as_bytes: Function = Function::from(signature)
            .with_comment(" Gets the encoded bytes.")
            .with_attribute("must_use")
            .with_access(Access::Public)
            .with_const(true)
            .with_literal("self.bytes");
        ImplBlock::from(self.ref_type(context, "'a"))
            .with_generic("'a")
            .with_comment(" Conversions")
            .with_function(as_bytes)
            .with_function(self.gen_ref_to_buf(context))
    }

    /// Generates the function that copies the bytes of a ref into an owned buf.
    fn gen_ref_to_buf<C>(&self, context: &C) -> Function
    where
        C: TypeDecContext,
    {
        let buf: String = self.form_ident(context, Form::Buf);
        let signature: Signature = Signature::from("to_buf")
            .with_receiver(Receiver::Borrowed)
            .with_result(format!("super::{buf}"));
        Function::from(signature)
            .with_comment(" Copies the bytes into an owned buf.")
            .with_access(Access::Public)
            .with_literal(format!(
                "unsafe {{ super::{buf}::new_unchecked(self.bytes.to_vec()) }}"
            ))
    }

    /// Generates the impl block with the decoding.
    ///
    /// # Note
    /// - The `decode` expression decodes the native type.
    pub(crate) fn gen_ref_decoding<C>(&self, context: &C, decode: String) -> ImplBlock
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
            .with_literal(decode);
        ImplBlock::from(self.ref_type(context, "'a"))
            .with_generic("'a")
            .with_comment(" Decoding")
            .with_function(decode)
    }
}
