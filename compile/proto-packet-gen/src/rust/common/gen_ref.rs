use crate::rust::{Form, RustGenerator, TypeDecContext};
use code_gen::WithStatements;
use code_gen::rust::{
    Access, Function, ImplBlock, Receiver, RustType, Signature, Struct as RustStruct,
    StructField as RustField, Var, WithAccess, WithAttributes, WithComments, WithFunctions,
    WithGenerics, WithReceiver, WithResult, WithStructFields, WithVarParams,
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
        self.add_type_attributes(
            &mut dec,
            context.is_deprecated(),
            &["Copy", "Clone", "Eq", "PartialEq", "Hash", "Debug"],
        );
        dec
    }

    /// Generates the start of the function of a ref that validates its bytes.
    ///
    /// # Note
    /// - A type that counts its levels validates in `validate_nested`, with the levels left.
    /// - A struct, a message or a variant needs one of the levels, and each value in it has one
    ///   less.
    /// - Any other type validates in `validate`, since its values fit wherever its type does.
    /// - The `support` module is imported when the validation `uses_support`.
    /// - Without the import, the levels are checked through the full path of the module.
    pub(crate) fn gen_ref_validate<C>(&self, context: &C, uses_support: bool) -> Function
    where
        C: TypeDecContext,
    {
        let support: &str = if uses_support {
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
        if uses_support {
            self.add_support_import(&mut validate);
        }
        if is_counted {
            validate.add_semi(format!("{support}::check_nested_levels(levels, 1)?"));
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

    /// Generates the equality of the ref and the native type.
    pub(crate) fn gen_ref_eq_native<C>(&self, context: &C) -> ImplBlock
    where
        C: TypeDecContext,
    {
        let native: String = format!("super::{}", self.form_ident(context, Form::Native));
        self.gen_partial_eq(
            self.ref_type(context, "'_"),
            native.as_str(),
            "other",
            "other == self",
        )
    }

    /// Generates the equality of the ref and the buf.
    pub(crate) fn gen_ref_eq_buf<C>(&self, context: &C) -> ImplBlock
    where
        C: TypeDecContext,
    {
        let buf: String = format!("super::{}", self.form_ident(context, Form::Buf));
        let ref_type: RustType = self.ref_type(context, "'_");
        self.gen_partial_eq(
            ref_type,
            buf.as_str(),
            "other",
            "self.bytes == other.as_bytes()",
        )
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
            .with_attribute("inline")
            .with_access(Access::Public)
            .with_const(true)
            .with_literal("self.bytes");
        let mut conversions: ImplBlock = ImplBlock::from(self.ref_type(context, "'a"))
            .with_generic("'a")
            .with_comment(" Conversions")
            .with_function(as_bytes);
        if self.has_writers() {
            conversions.add_function(self.gen_ref_to_buf(context));
        }
        conversions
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
