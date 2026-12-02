use crate::rust::{Form, RustGenerator, TypeDecContext};
use code_gen::rust::{
    ConstInit, Function, ImplBlock, Receiver, Signature, Var, WithFunctions, WithReceiver,
    WithResult, WithTypeDecs, WithUnsafeFlag, WithVarParams,
};
use code_gen::{Literal, WithStatements};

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
        if context.field_with_rust_name(name).is_some() {
            format!("<Self as {}::Element>::{name}<'_>", Self::IO)
        } else {
            format!("Self::{name}<'_>")
        }
    }

    /// Generates the `Source` & the `Element` impls, so the type can be written & read as a value.
    ///
    /// # Note
    /// - An element is read as the ref of the type, & is the view of the type in a list view.
    /// - The ref & the view are named like the `element_type` function names them.
    /// - The functions use the type's own validation, decoding & encoding.
    /// - A type that counts its levels validates an element with the levels left for it.
    /// - A type that counts its levels gets the length of a value with `len_nested`.
    /// - The runtime checks the most levels of a type that doesn't count them.
    /// - The `constants` & the named `functions` are added to the impl of their trait.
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
        let (mut source_functions, mut element_functions): (Vec<_>, Vec<_>) = all_functions
            .into_iter()
            .partition(|(name, _): &(&str, Function)| Self::SOURCE_FUNCTIONS.contains(name));
        self.sort_functions(&Self::SOURCE_FUNCTIONS, &mut source_functions);
        self.sort_functions(&Self::ELEMENT_FUNCTIONS, &mut element_functions);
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

    /// Creates the `Element` impl block of the native type, with its types & its constants.
    fn element_impl_block<C>(&self, context: &C) -> ImplBlock
    where
        C: TypeDecContext,
    {
        let ref_ident: String = self.form_ident(context, Form::Ref);
        let view: String = self.form_ident(context, Form::View);
        let size: String = match context.fixed_size() {
            Some(size) => format!("Some({size})"),
            None => "None".to_string(),
        };
        let levels: String = match context.levels().most() {
            Some(most) => format!("Some({most})"),
            None => "None".to_string(),
        };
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

    /// Generates the `Element` functions that validate, read & decode an encoded element.
    fn element_decode_functions<C>(&self, context: &C) -> Vec<(&'static str, Function)>
    where
        C: TypeDecContext,
    {
        let ref_ident: String = self.form_ident(context, Form::Ref);
        let ref_type: String = self.element_type(context, Form::Ref);
        let validate: Function = Function::from(
            Signature::from("validate_element")
                .with_param(Var::from(("bytes", "&[u8]")))
                .with_result(format!("Result<(), {}>", Self::ERROR)),
        )
        .with_literal(format!("super::{ref_ident}::validate(bytes)"));
        let read: Function = Function::from(
            Signature::from("read_element_unchecked")
                .with_unsafe(true)
                .with_param(Var::from(("bytes", "&[u8]")))
                .with_result(ref_type.as_str()),
        )
        .with_literal(format!(
            "unsafe {{ super::{ref_ident}::new_unchecked(bytes) }}"
        ));
        let decode: Function = Function::from(
            Signature::from("decode_element")
                .with_param(Var::from(("element", ref_type.as_str())))
                .with_result("Self"),
        )
        .with_literal("element.decode()");
        let mut functions: Vec<(&'static str, Function)> = vec![
            ("validate_element", validate),
            ("read_element_unchecked", read),
            ("decode_element", decode),
        ];
        if context.levels().is_counted() {
            functions.push(("validate_nested_element", self.validate_nested(&ref_ident)));
        }
        functions
    }

    /// Generates the `Element` function that validates an element of the counted levels.
    fn validate_nested(&self, ref_ident: &str) -> Function {
        Function::from(
            Signature::from("validate_nested_element")
                .with_param(Var::from(("bytes", "&[u8]")))
                .with_param(Var::from(("levels", "usize")))
                .with_result(format!("Result<(), {}>", Self::ERROR)),
        )
        .with_literal(format!(
            "super::{ref_ident}::validate_nested(bytes, levels)"
        ))
    }

    /// Generates the functions that view, compare, measure & encode a value.
    fn element_encode_functions<C>(&self, context: &C) -> Vec<(&'static str, Function)>
    where
        C: TypeDecContext,
    {
        let ref_type: String = self.element_type(context, Form::Ref);
        let view_type: String = self.element_type(context, Form::View);
        let view_from: String = self.view_from_path(
            format!("super::{}", self.form_ident(context, Form::View)).as_str(),
            context.field_with_rust_name(Self::FROM).is_some(),
        );
        let element_view: Function = Function::from(
            Signature::from("element_view")
                .with_receiver(Receiver::Borrowed)
                .with_result(view_type.as_str()),
        )
        .with_literal(format!("{view_from}(self)"));
        let ref_view: Function = Function::from(
            Signature::from("ref_view")
                .with_param(Var::from(("element", ref_type.as_str())))
                .with_result(view_type.as_str()),
        )
        .with_literal(format!("{view_from}(element)"));
        let eq: Function = Function::from(
            Signature::from("eq_element")
                .with_receiver(Receiver::Borrowed)
                .with_param(Var::from(("element", ref_type.as_str())))
                .with_result("bool"),
        )
        .with_literal("*self == element");
        vec![
            ("element_view", element_view),
            ("ref_view", ref_view),
            ("eq_element", eq),
            ("source_len", self.native_source_len()),
            (
                "encode_source_unchecked",
                self.native_encode_source_unchecked(),
            ),
        ]
    }

    /// Generates the `Source` function that gets the encoded length of a native value.
    fn native_source_len(&self) -> Function {
        Function::from(
            Signature::from("source_len")
                .with_receiver(Receiver::Borrowed)
                .with_result(format!("Result<usize, {}>", Self::ERROR)),
        )
        .with_literal("Self::encoded_len(self)")
    }

    /// Generates the `Source` function that encodes a native value.
    fn native_encode_source_unchecked(&self) -> Function {
        Function::from(
            Signature::from("encode_source_unchecked")
                .with_unsafe(true)
                .with_receiver(Receiver::Borrowed)
                .with_param(Var::from(("target", "&mut [u8]")))
                .with_result("usize"),
        )
        .with_literal("unsafe { Self::encode_to_slice_unchecked(self, target) }")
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
