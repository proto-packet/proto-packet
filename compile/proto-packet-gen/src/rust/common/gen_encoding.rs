use crate::rust::{RustGenerator, TypeDecContext};
use code_gen::WithStatements;
use code_gen::rust::{
    Access, Function, ImplBlock, Receiver, RustType, Signature, UnsafeBlock, Var, WithAccess,
    WithComments, WithFunctions, WithReceiver, WithResult, WithUnsafeFlag, WithVarParams,
};

impl RustGenerator {
    //! Encoding

    /// Generates the impl block with the encoding of the `target` type of a `noun`.
    ///
    /// # Note
    /// - The block has the `encoded_len` & the `unchecked` encoding functions.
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
    /// - The function runs the unsafe `statements` on the `target` slice & ends with the `result`.
    /// - The statements are one unsafe block, & the `support` module is imported when they use it.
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

    /// Adds the unsafe `statements` to the `function`, as one unsafe block & an empty line.
    ///
    /// # Note
    /// - The `support` module is imported before the block when the statements use it.
    pub(crate) fn add_unsafe_statements(&self, function: &mut Function, statements: Vec<String>) {
        self.add_support_import_if_used(function, &statements);
        if let Some(block) = self.unsafe_block(statements) {
            function.add_statement(block);
            function.add_empty_line();
        }
    }

    /// Generates the impl block with the encoding of the encoded `target` type, by copying its bytes.
    pub(crate) fn gen_encoded_form_encoding<C, T>(&self, context: &C, target: T) -> ImplBlock
    where
        C: TypeDecContext,
        T: Into<RustType>,
    {
        let noun: &str = context.noun();
        match context.fixed_size() {
            Some(size) => {
                let encoded_len: Function = self
                    .gen_encoded_len(noun)
                    .with_literal(format!("Ok({size})"));
                let unchecked: Function = self
                    .gen_encode_to_slice_unchecked(noun, "target")
                    .with_semi(format!("target[..{size}].copy_from_slice(self.as_bytes())"))
                    .with_literal(size.to_string());
                self.gen_encoding(target, noun, encoded_len, unchecked)
            }
            None => {
                let encoded_len: Function = self
                    .gen_encoded_len(noun)
                    .with_literal("Ok(self.as_bytes().len())");
                let unchecked: Function = self
                    .gen_encode_to_slice_unchecked(noun, "target")
                    .with_semi("let bytes: &[u8] = self.as_bytes()")
                    .with_semi("target[..bytes.len()].copy_from_slice(bytes)")
                    .with_literal("bytes.len()");
                self.gen_encoding(target, noun, encoded_len, unchecked)
            }
        }
    }

    /// Adds the unsafe statements to the `function`, as one unsafe block.
    ///
    /// # Note
    /// - The `statements` fn makes the statements with the path of the `support` module it is given.
    /// - A single statement is one line with the full path of the `support` module.
    /// - A run of statements is a block, & the `support` module is imported when they use it.
    pub(crate) fn add_unsafe_run<S>(&self, function: &mut Function, statements: S)
    where
        S: Fn(&str) -> Vec<String>,
    {
        let run: Vec<String> = statements(Self::SUPPORT_LOCAL);
        if run.len() == 1 {
            for statement in statements(Self::SUPPORT) {
                function.add_semi(format!("unsafe {{ {statement} }}"));
            }
        } else {
            self.add_support_import_if_used(function, &run);
            if let Some(block) = self.unsafe_block(run) {
                function.add_statement(block);
            }
        }
    }

    /// Adds the import of the `support` module to the `function` if one of the `statements` uses it.
    pub(crate) fn add_support_import_if_used(
        &self,
        function: &mut Function,
        statements: &[String],
    ) {
        let prefix: String = format!("{}::", Self::SUPPORT_LOCAL);
        if statements
            .iter()
            .any(|statement: &String| statement.contains(prefix.as_str()))
        {
            self.add_support_import(function);
        }
    }

    /// Adds the import of the `support` module of the runtime to the start of the `function`.
    ///
    /// # Note
    /// - The import is in the function, since the name could be taken in the file.
    pub(crate) fn add_support_import(&self, function: &mut Function) {
        function.add_semi(format!("use {}", Self::SUPPORT));
        function.add_empty_line();
    }

    /// Gets the one unsafe block of the `statements`, if there are any.
    pub(crate) fn unsafe_block(&self, statements: Vec<String>) -> Option<UnsafeBlock> {
        if statements.is_empty() {
            return None;
        }
        let mut block: UnsafeBlock = UnsafeBlock::default();
        for statement in statements {
            block.add_semi(statement);
        }
        Some(block)
    }
}

impl RustGenerator {
    //! Decoding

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
