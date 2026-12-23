use crate::rust::{Form, RustGenerator, TypeDecContext};
use code_gen::rust::{
    ConstInit, Function, ImplBlock, Receiver, RustType, Signature, Var, WithAttributes,
    WithFunctions, WithReceiver, WithResult, WithTypeDecs, WithUnsafeFlag, WithVarParams,
};
use code_gen::{Literal, WithStatements};

/// The functions of an impl, each with its name.
type NamedFunctions = Vec<(&'static str, Function)>;

impl RustGenerator {
    //! Constants

    /// The functions of the `Source` trait of the runtime, in the order the trait declares them.
    const SOURCE_FUNCTIONS: [&str; 4] = [
        "source_len",
        "source_len_nested",
        "encode_source_unchecked",
        "encode_sources_unchecked",
    ];

    /// The functions of the `Element` trait of the runtime, in the order the trait declares them.
    const ELEMENT_FUNCTIONS: [&str; 13] = [
        "validate_element",
        "validate_nested_element",
        "validate_elements",
        "read_element_unchecked",
        "decode_element",
        "decode_element_boxed",
        "decode_elements_unchecked",
        "element_view",
        "ref_view",
        "eq_element",
        "cmp_element",
        "cmp_refs",
        "cmp_element_bytes",
    ];
}

impl RustGenerator {
    //! Elements

    /// Gets the path of the type of the `form` in the `Element` impl. (ex: `Self::Ref<'_>`)
    ///
    /// # Note
    /// - A variant with a case named like the form gets the path through the trait.
    /// - The `Self::Ref` of a variant with a `Ref` case would be the case.
    pub(crate) fn element_type<C>(&self, context: &C, form: Form) -> String
    where
        C: TypeDecContext,
    {
        let name: &str = form.type_suffix();
        if context.is_member_named(name) {
            format!("<Self as {}::Element>::{name}<'_>", Self::IO)
        } else {
            format!("Self::{name}<'_>")
        }
    }

    /// Generates the `Source` and the `Element` impls, so the type can be written and read as a
    /// value.
    ///
    /// # Note
    /// - An element is read as the ref of the type, and is the view of the type in a list view.
    /// - The ref and the view are named like the `element_type` function names them.
    /// - The functions use the type's own validation, decoding and encoding.
    /// - A type that counts its levels validates an element with the levels left for it.
    /// - A type that counts its levels gets the length of a value with `len_nested`.
    /// - The runtime checks the most levels of a type that doesn't count them.
    /// - The `constants` and the named `functions` are added to the impl of their trait.
    /// - Every function of an impl is in the order of its trait.
    pub(crate) fn gen_native_element<C>(
        &self,
        context: &C,
        len_nested: Option<Function>,
        constants: Vec<ConstInit>,
        functions: Vec<(&'static str, Function)>,
    ) -> [ImplBlock; 2]
    where
        C: TypeDecContext,
    {
        let mut all_functions: Vec<(&'static str, Function)> =
            self.element_decode_functions(context);
        all_functions.extend(self.element_encode_functions(context));
        all_functions
            .extend(len_nested.map(|len_nested: Function| (Self::SOURCE_LEN_NESTED, len_nested)));
        all_functions.extend(functions);
        let (source_functions, element_functions): (NamedFunctions, NamedFunctions) =
            self.split_trait_functions(all_functions);
        let mut source: ImplBlock = self.native_source_impl_block(context);
        for (_, function) in source_functions {
            source.add_function(function);
        }
        let mut element: ImplBlock = self.element_impl_block(context);
        for constant in constants {
            element.add_constant(constant);
        }
        for (_, function) in element_functions {
            element.add_function(function);
        }
        [source, element]
    }

    /// Splits the named functions of the `Source` and the `Element` impls, each in the trait order.
    fn split_trait_functions(&self, functions: NamedFunctions) -> (NamedFunctions, NamedFunctions) {
        let (mut source, mut element): (NamedFunctions, NamedFunctions) = functions
            .into_iter()
            .partition(|(name, _): &(&str, Function)| Self::SOURCE_FUNCTIONS.contains(name));
        self.sort_functions(&Self::SOURCE_FUNCTIONS, &mut source);
        self.sort_functions(&Self::ELEMENT_FUNCTIONS, &mut element);
        (source, element)
    }

    /// Creates the `Source` impl block of the native type, which is the source of itself.
    fn native_source_impl_block<C>(&self, context: &C) -> ImplBlock
    where
        C: TypeDecContext,
    {
        ImplBlock::from(self.form_ident(context, Form::Native))
            .with_unsafe(true)
            .with_for_trait(format!("{}::Source", Self::IO).as_str())
            .with_type_dec(Var::from(("Native", "Self")))
    }

    /// Creates the `Element` impl block of the native type, with its types and its constants.
    fn element_impl_block<C>(&self, context: &C) -> ImplBlock
    where
        C: TypeDecContext,
    {
        let ref_ident: String = self.form_ident(context, Form::Ref);
        let view: String = self.form_ident(context, Form::View);
        let size: String = format!("{:?}", context.fixed_size());
        let levels: String = format!("{:?}", context.levels().most());
        ImplBlock::from(self.form_ident(context, Form::Native))
            .with_unsafe(true)
            .with_for_trait(format!("{}::Element", Self::IO).as_str())
            .with_type_dec(Var::from(("Ref<'a>", format!("super::{ref_ident}<'a>"))))
            .with_type_dec(Var::from(("View<'a>", format!("super::{view}<'a>"))))
            .with_constant(ConstInit::from((
                Var::from(("SIZE", "Option<usize>")),
                Literal::from(size),
            )))
            .with_constant(ConstInit::from((
                Var::from(("LEVELS", "Option<usize>")),
                Literal::from(levels),
            )))
    }

    /// Generates the `Element` functions that validate, read and decode an encoded element.
    fn element_decode_functions<C>(&self, context: &C) -> NamedFunctions
    where
        C: TypeDecContext,
    {
        let ref_ident: String = self.form_ident(context, Form::Ref);
        let ref_type: String = self.element_type(context, Form::Ref);
        let mut functions: NamedFunctions = vec![
            self.validate_element_fn(ref_ident.as_str()),
            self.read_element_fn(ref_ident.as_str(), ref_type.as_str()),
            self.decode_element_fn(ref_type.as_str()),
        ];
        if context.levels().is_counted() {
            functions.push(self.validate_nested_element_fn(ref_ident.as_str()));
        }
        functions
    }

    /// Generates the `Element` function that validates an element, through the ref.
    fn validate_element_fn(&self, ref_ident: &str) -> (&'static str, Function) {
        let name: &'static str = "validate_element";
        let signature: Signature = Signature::from(name)
            .with_param(Var::from(("bytes", "&[u8]")))
            .with_result(format!("Result<(), {}>", Self::ERROR));
        let body: String = format!("super::{ref_ident}::validate(bytes)");
        (name, Function::from(signature).with_literal(body))
    }

    /// Generates the `Element` function that reads an element as the ref of the `ref_type`.
    fn read_element_fn(&self, ref_ident: &str, ref_type: &str) -> (&'static str, Function) {
        let name: &'static str = "read_element_unchecked";
        let signature: Signature = Signature::from(name)
            .with_unsafe(true)
            .with_param(Var::from(("bytes", "&[u8]")))
            .with_result(ref_type);
        let body: String = format!("unsafe {{ super::{ref_ident}::new_unchecked(bytes) }}");
        (name, Function::from(signature).with_literal(body))
    }

    /// Generates the `Element` function that decodes an element from the ref of the `ref_type`.
    fn decode_element_fn(&self, ref_type: &str) -> (&'static str, Function) {
        let name: &'static str = "decode_element";
        let signature: Signature = Signature::from(name)
            .with_param(Var::from(("element", ref_type)))
            .with_result("Self");
        (
            name,
            Function::from(signature).with_literal("element.decode()"),
        )
    }

    /// Generates the `Element` function that validates an element with the levels left for it.
    fn validate_nested_element_fn(&self, ref_ident: &str) -> (&'static str, Function) {
        let name: &'static str = "validate_nested_element";
        let signature: Signature = Signature::from(name)
            .with_param(Var::from(("bytes", "&[u8]")))
            .with_param(Var::from(("levels", "usize")))
            .with_result(format!("Result<(), {}>", Self::ERROR));
        let body: String = format!("super::{ref_ident}::validate_nested(bytes, levels)");
        (name, Function::from(signature).with_literal(body))
    }

    /// Generates the functions that view, compare, measure and encode a value.
    fn element_encode_functions<C>(&self, context: &C) -> NamedFunctions
    where
        C: TypeDecContext,
    {
        let ref_type: String = self.element_type(context, Form::Ref);
        let view_type: String = self.element_type(context, Form::View);
        let view_from: String = self.view_from_path(
            format!("super::{}", self.form_ident(context, Form::View)).as_str(),
            context.field_with_rust_name(Self::FROM).is_some(),
        );
        vec![
            self.element_view_fn(view_type.as_str(), view_from.as_str()),
            self.ref_view_fn(ref_type.as_str(), view_type.as_str(), view_from.as_str()),
            self.eq_element_fn(ref_type.as_str()),
            ("source_len", self.gen_source_len()),
            (
                "encode_source_unchecked",
                self.gen_encode_source_unchecked(),
            ),
        ]
    }

    /// Generates the `Element` function that views a value, with the `view_from` function.
    fn element_view_fn(&self, view_type: &str, view_from: &str) -> (&'static str, Function) {
        let name: &'static str = "element_view";
        let signature: Signature = Signature::from(name)
            .with_receiver(Receiver::Borrowed)
            .with_result(view_type);
        (
            name,
            Function::from(signature).with_literal(format!("{view_from}(self)")),
        )
    }

    /// Generates the `Element` function that views a ref, with the `view_from` function.
    fn ref_view_fn(
        &self,
        ref_type: &str,
        view_type: &str,
        view_from: &str,
    ) -> (&'static str, Function) {
        let name: &'static str = "ref_view";
        let signature: Signature = Signature::from(name)
            .with_param(Var::from(("element", ref_type)))
            .with_result(view_type);
        (
            name,
            Function::from(signature).with_literal(format!("{view_from}(element)")),
        )
    }

    /// Generates the `Element` function that checks if a value equals a ref.
    fn eq_element_fn(&self, ref_type: &str) -> (&'static str, Function) {
        let name: &'static str = "eq_element";
        let signature: Signature = Signature::from(name)
            .with_receiver(Receiver::Borrowed)
            .with_param(Var::from(("element", ref_type)))
            .with_result("bool");
        (
            name,
            Function::from(signature).with_literal("*self == element"),
        )
    }

    /// Generates the `Source` function that gets the encoded length of a value or a builder.
    pub(crate) fn gen_source_len(&self) -> Function {
        Function::from(
            Signature::from("source_len")
                .with_receiver(Receiver::Borrowed)
                .with_result(format!("Result<usize, {}>", Self::ERROR)),
        )
        .with_literal("Self::encoded_len(self)")
    }

    /// Generates the `Source` function that encodes a native value or a builder.
    pub(crate) fn gen_encode_source_unchecked(&self) -> Function {
        Function::from(
            Signature::from("encode_source_unchecked")
                .with_unsafe(true)
                .with_receiver(Receiver::Borrowed)
                .with_param(Var::from(("target", "&mut [u8]")))
                .with_result("usize"),
        )
        .with_literal("unsafe { Self::encode_to_slice_unchecked(self, target) }")
    }

    /// Generates the `Source` impl of an encoded form (`Ref`, `Mut`, or `Buf`).
    ///
    /// # Note
    /// - A counted type validates nested levels in `source_len_nested` before reporting its length.
    /// - `source_bytes` exposes the already-encoded bytes for zero-copy writes.
    pub(crate) fn gen_encoded_form_source<C, T>(&self, context: &C, target: T) -> ImplBlock
    where
        C: TypeDecContext,
        T: Into<RustType>,
    {
        let native: String = self.form_ident(context, Form::Native);
        let ref_ident: String = self.form_ident(context, Form::Ref);
        let mut source: ImplBlock = ImplBlock::from(target)
            .with_unsafe(true)
            .with_for_trait(format!("{}::Source", Self::IO).as_str())
            .with_type_dec(Var::from(("Native", format!("super::{native}"))));
        source.add_function(self.gen_source_len().with_attribute("inline"));
        if context.levels().is_counted() {
            let nested: Function = Function::from(
                Signature::from("source_len_nested")
                    .with_receiver(Receiver::Borrowed)
                    .with_param(Var::from(("levels", "usize")))
                    .with_result(format!("Result<usize, {}>", Self::ERROR)),
            )
            .with_attribute("inline")
            .with_semi(format!(
                "super::{ref_ident}::validate_nested(Self::as_bytes(self), levels)?"
            ))
            .with_literal("Self::encoded_len(self)");
            source.add_function(nested);
        }
        let source_bytes: Function = Function::from(
            Signature::from("source_bytes")
                .with_receiver(Receiver::Borrowed)
                .with_result("Option<&[u8]>"),
        )
        .with_attribute("inline")
        .with_literal("Some(Self::as_bytes(self))");
        source.add_function(source_bytes);
        source.with_function(self.gen_encode_source_unchecked().with_attribute("inline"))
    }

    /// Generates the `Source` impl of the view enum.
    pub(crate) fn gen_view_source<C>(&self, context: &C) -> ImplBlock
    where
        C: TypeDecContext,
    {
        let native: String = self.form_ident(context, Form::Native);
        let ref_ident: String = self.form_ident(context, Form::Ref);
        let view: String = format!("{}<'_>", self.form_ident(context, Form::View));
        let mut source: ImplBlock = ImplBlock::from(view)
            .with_unsafe(true)
            .with_for_trait(format!("{}::Source", Self::IO).as_str())
            .with_type_dec(Var::from(("Native", format!("super::{native}"))));
        source.add_function(self.gen_source_len().with_attribute("inline"));
        if context.levels().is_counted() {
            let nested: Function = Function::from(
                Signature::from("source_len_nested")
                    .with_receiver(Receiver::Borrowed)
                    .with_param(Var::from(("levels", "usize")))
                    .with_result(format!("Result<usize, {}>", Self::ERROR)),
            )
            .with_attribute("inline")
            .with_statement(self.view_match(
                format!(
                    "<super::{native} as {}::Source>::source_len_nested(native, levels)",
                    Self::IO
                ),
                format!(
                    "<super::{ref_ident}<'_> as {}::Source>::source_len_nested(encoded, levels)",
                    Self::IO
                ),
            ));
            source.add_function(nested);
        }
        let source_bytes: Function = Function::from(
            Signature::from("source_bytes")
                .with_receiver(Receiver::Borrowed)
                .with_result("Option<&[u8]>"),
        )
        .with_attribute("inline")
        .with_literal(format!(
            "match self {{ Self::{}(_) => None, Self::{}(encoded) => Some(encoded.as_bytes()), }}",
            Self::VIEW_NATIVE,
            Self::VIEW_ENCODED
        ));
        source.add_function(source_bytes);
        source.with_function(self.gen_encode_source_unchecked().with_attribute("inline"))
    }

    /// Sorts the `functions` in the `order` their trait declares them.
    fn sort_functions(&self, order: &[&str], functions: &mut [(&'static str, Function)]) {
        functions.sort_by_key(|(name, _): &(&str, Function)| {
            let position: Option<usize> = order.iter().position(|function: &&str| function == name);
            debug_assert!(
                position.is_some(),
                "`{name}` must be a function of the trait"
            );
            position
        });
    }
}
