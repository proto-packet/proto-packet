use crate::rust::{Form, RustGenerator, TypeDecContext};
use code_gen::WithStatements;
use code_gen::rust::{
    Access, Function, ImplBlock, Receiver, RustType, Signature, Var, WithAccess, WithComments,
    WithFunctions, WithReceiver, WithResult, WithUnsafeFlag, WithVarParams,
};

impl RustGenerator {
    //! Encoding

    /// Generates the impl block with the encoding of the `target` type of a `noun`.
    ///
    /// # Note
    /// - The block has the `encoded_len` and the `unchecked` encoding functions.
    /// - The function that checks the `target` slice is the same for every form.
    pub(crate) fn gen_encoding<T>(
        &self,
        target: T,
        noun: &str,
        encoded_len: Function,
        unchecked: Function,
    ) -> ImplBlock
    where
        T: Into<RustType>,
    {
        ImplBlock::from(target)
            .with_comment(" Encoding")
            .with_function(encoded_len)
            .with_function(self.gen_encode_to_slice(noun))
            .with_function(self.gen_encode_to_vec(noun))
            .with_function(unchecked)
    }

    /// Generates the function that encodes a `noun` to a new vec.
    pub(crate) fn gen_encode_to_vec(&self, noun: &str) -> Function {
        let signature: Signature = Signature::from("encode_to_vec")
            .with_receiver(Receiver::Borrowed)
            .with_result(format!("Result<Vec<u8>, {}>", Self::ERROR));
        Function::from(signature)
            .with_comment(format!(" Encodes the {noun} to a new vec."))
            .with_comment("")
            .with_comment(" # Errors")
            .with_comment(format!(" Returns an error if the {noun} can't be encoded."))
            .with_access(Access::Public)
            .with_semi("let mut bytes: Vec<u8> = vec![0; self.encoded_len()?]")
            .with_semi("unsafe { self.encode_to_slice_unchecked(bytes.as_mut_slice()) }")
            .with_literal("Ok(bytes)")
    }

    /// Generates the function that encodes a `noun` to a slice after checking its length.
    pub(crate) fn gen_encode_to_slice(&self, noun: &str) -> Function {
        let signature: Signature = Signature::from("encode_to_slice")
            .with_receiver(Receiver::Borrowed)
            .with_param(Var::from(("target", "&mut [u8]")))
            .with_result(format!("Result<usize, {}>", Self::ERROR));
        Function::from(signature)
            .with_comment(format!(" Encodes the {noun} to the `target` slice."))
            .with_comment("")
            .with_comment(" Returns the encoded length.")
            .with_comment("")
            .with_comment(" # Errors")
            .with_comment(format!(
                " Returns an error if the {noun} can't be encoded or the `target` is too short."
            ))
            .with_access(Access::Public)
            .with_semi(format!(
                "{}::check_len(target, self.encoded_len()?)?",
                Self::SUPPORT
            ))
            .with_literal("Ok(unsafe { self.encode_to_slice_unchecked(target) })")
    }

    /// Generates the start of the function that gets the encoded length of a `noun`.
    pub(crate) fn gen_encoded_len(&self, noun: &str) -> Function {
        let signature: Signature = Signature::from("encoded_len")
            .with_receiver(Receiver::Borrowed)
            .with_result(format!("Result<usize, {}>", Self::ERROR));
        Function::from(signature)
            .with_comment(" Gets the encoded length.")
            .with_comment("")
            .with_comment(" # Errors")
            .with_comment(format!(" Returns an error if the {noun} can't be encoded."))
            .with_access(Access::Public)
    }

    /// Generates the start of the function that encodes a `noun` to a slice without checking it.
    ///
    /// # Note
    /// - The `target` is the name of the slice parameter.
    pub(crate) fn gen_encode_to_slice_unchecked(&self, noun: &str, target: &str) -> Function {
        let signature: Signature = Signature::from("encode_to_slice_unchecked")
            .with_unsafe(true)
            .with_receiver(Receiver::Borrowed)
            .with_param(Var::from((target, "&mut [u8]")))
            .with_result("usize");
        Function::from(signature)
            .with_comment(format!(
                " Encodes the {noun} to the `target` slice, without checking it."
            ))
            .with_comment("")
            .with_comment(" Returns the encoded length.")
            .with_comment("")
            .with_comment(" # Safety")
            .with_comment(" The `target` must be at least the encoded length.")
            .with_access(Access::Public)
    }

    /// Generates the function that encodes a `noun` to a slice without checking it.
    ///
    /// # Note
    /// - The function runs the unsafe `statements` on the `target` slice and ends with the
    ///   `result`.
    /// - The statements are one unsafe block, and the `support` module is imported when they use
    ///   it.
    pub(crate) fn gen_encode_to_slice_unchecked_with(
        &self,
        noun: &str,
        statements: Vec<String>,
        result: String,
    ) -> Function {
        let target: &str = if statements.is_empty() {
            "_target"
        } else {
            "target"
        };
        let mut function: Function = self.gen_encode_to_slice_unchecked(noun, target);
        self.add_unsafe_statements(&mut function, statements);
        function.add_literal(result);
        function
    }

    /// Generates the impl block with the encoding of the encoded `target` type, by a copy of it.
    pub(crate) fn gen_encoded_form_encoding<C, T>(&self, context: &C, target: T) -> ImplBlock
    where
        C: TypeDecContext,
        T: Into<RustType>,
    {
        let noun: &str = context.noun();
        let (encoded_len, copy, len): (String, Vec<String>, String) = match context.fixed_size() {
            Some(size) => (
                format!("Ok({size})"),
                vec![format!("target[..{size}].copy_from_slice(self.as_bytes())")],
                size.to_string(),
            ),
            None => (
                "Ok(self.as_bytes().len())".to_string(),
                vec![
                    "let bytes: &[u8] = self.as_bytes()".to_string(),
                    "target[..bytes.len()].copy_from_slice(bytes)".to_string(),
                ],
                "bytes.len()".to_string(),
            ),
        };
        let mut unchecked: Function = self.gen_encode_to_slice_unchecked(noun, "target");
        for statement in copy {
            unchecked.add_semi(statement);
        }
        let encoded_len: Function = self.gen_encoded_len(noun).with_literal(encoded_len);
        self.gen_encoding(target, noun, encoded_len, unchecked.with_literal(len))
    }
}

impl RustGenerator {
    //! Decoding

    /// Generates the impl block with the decoding of the native type of the `context`.
    ///
    /// # Note
    /// - A slice is validated and decoded by the ref.
    /// - The `decode_unchecked` function decodes bytes that are already validated.
    pub(crate) fn gen_native_decoding<C>(
        &self,
        context: &C,
        decode_unchecked: Function,
    ) -> ImplBlock
    where
        C: TypeDecContext,
    {
        let ref_ident: String = self.form_ident(context, Form::Ref);
        let decode_from_slice: Function = self.gen_decode_from_slice(
            context.noun(),
            format!("Ok(super::{ref_ident}::new(bytes)?.decode())"),
        );
        ImplBlock::from(self.form_ident(context, Form::Native))
            .with_comment(" Decoding")
            .with_function(decode_from_slice)
            .with_function(decode_unchecked)
    }

    /// Generates the start of the `decode_unchecked` function of a native `noun`.
    pub(crate) fn gen_decode_unchecked(&self, noun: &str) -> Function {
        let signature: Signature = Signature::from("decode_unchecked")
            .with_unsafe(true)
            .with_param(Var::from(("bytes", "&[u8]")))
            .with_result("Self");
        Function::from(signature)
            .with_comment(format!(
                " Decodes the {noun} from the `bytes`, without validating them."
            ))
            .with_comment("")
            .with_comment(" # Safety")
            .with_comment(" The `bytes` must be a valid encoding.")
            .with_access(Access::Public)
    }

    /// Generates the function that decodes the `form` from a slice with the `expression`.
    pub(crate) fn gen_decode_from_slice(&self, form: &str, expression: String) -> Function {
        let signature: Signature = Signature::from("decode_from_slice")
            .with_param(Var::from(("bytes", "&[u8]")))
            .with_result(format!("Result<Self, {}>", Self::ERROR));
        Function::from(signature)
            .with_comment(format!(" Decodes the {form} from the `bytes`."))
            .with_comment("")
            .with_comment(" # Errors")
            .with_comment(" Returns an error if the `bytes` are not a valid encoding.")
            .with_access(Access::Public)
            .with_literal(expression)
    }

    /// Gets the name of the function of the runtime that decodes a value, in a box if `is_boxed`.
    pub(crate) fn decode_function(&self, is_boxed: bool) -> &'static str {
        if is_boxed {
            "decode_boxed_unchecked"
        } else {
            "decode_unchecked"
        }
    }
}
