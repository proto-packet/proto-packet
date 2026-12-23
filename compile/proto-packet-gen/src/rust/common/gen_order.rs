use crate::rust::{Form, RustGenerator, TypeDecContext};
use code_gen::rust::{
    ConstInit, Function, ImplBlock, Receiver, Signature, Var, WithFunctions, WithReceiver,
    WithResult, WithVarParams,
};
use code_gen::{Literal, WithStatements};

impl RustGenerator {
    //! Order

    /// Generates the `PartialOrd` impl of the type with the `type_ident`, through its `Ord` impl.
    ///
    /// # Note
    /// - The `Ord` impl is called through the trait, since a getter of the type can be named `cmp`.
    pub(crate) fn gen_partial_ord(&self, type_ident: String) -> ImplBlock {
        let signature: Signature = Signature::from("partial_cmp")
            .with_receiver(Receiver::Borrowed)
            .with_param(Var::from(("other", "&Self")))
            .with_result(format!("Option<{}>", Self::ORDERING));
        ImplBlock::from(type_ident)
            .with_for_trait("PartialOrd")
            .with_function(Function::from(signature).with_literal("Some(Ord::cmp(self, other))"))
    }

    /// Generates the `Source` and the `Element` impls of a type that is ordered by its encoded
    /// bytes.
    ///
    /// # Note
    /// - A type ordered by its bytes can be an element of a list or a key of a map.
    /// - A map encodes a key once to find it, since the key is ordered by its bytes.
    /// - Two read values are compared by their bytes, without decoding them.
    /// - A type that counts its levels gets the length of an element with `len_nested`.
    /// - A type that `is_never_zero` says so, and an option of it has no presence byte.
    pub(crate) fn gen_element_by_bytes<C>(
        &self,
        context: &C,
        len_nested: Option<Function>,
        is_never_zero: bool,
    ) -> [ImplBlock; 2]
    where
        C: TypeDecContext,
    {
        let mut constants: Vec<ConstInit> = vec![ConstInit::from((
            Var::from(("IS_ORDERED_BY_BYTES", "bool")),
            Literal::from("true"),
        ))];
        if is_never_zero {
            constants.push(ConstInit::from((
                Var::from(("IS_NEVER_ZERO", "bool")),
                Literal::from("true"),
            )));
        }
        let functions: Vec<(&'static str, Function)> = self.by_bytes_functions(context);
        self.gen_native_element(context, len_nested, constants, functions)
    }

    /// Generates the `Element` functions that compare values by their encoded bytes.
    ///
    /// # Note
    /// - The ref is named like the `element_type` function names it.
    fn by_bytes_functions<C>(&self, context: &C) -> Vec<(&'static str, Function)>
    where
        C: TypeDecContext,
    {
        let ref_type: String = self.element_type(context, Form::Ref);
        vec![
            self.cmp_element_by_bytes(ref_type.as_str()),
            self.cmp_refs_by_bytes(ref_type.as_str()),
            self.cmp_element_bytes_fn(),
        ]
    }

    /// Generates the `Element` function that compares a value to a ref by their bytes.
    fn cmp_element_by_bytes(&self, ref_type: &str) -> (&'static str, Function) {
        let name: &'static str = "cmp_element";
        let signature: Signature = Signature::from(name)
            .with_receiver(Receiver::Borrowed)
            .with_param(Var::from(("element", ref_type)))
            .with_result(Self::ORDERING);
        let body: String = format!(
            "{}::cmp_encoded_to_bytes(self, element.as_bytes())",
            Self::SUPPORT
        );
        (name, Function::from(signature).with_literal(body))
    }

    /// Generates the `Element` function that compares two refs by their bytes.
    fn cmp_refs_by_bytes(&self, ref_type: &str) -> (&'static str, Function) {
        let name: &'static str = "cmp_refs";
        let signature: Signature = Signature::from(name)
            .with_param(Var::from(("a", ref_type)))
            .with_param(Var::from(("b", ref_type)))
            .with_result(Self::ORDERING);
        (
            name,
            Function::from(signature).with_literal("Ord::cmp(a.as_bytes(), b.as_bytes())"),
        )
    }

    /// Generates the `Element` function that compares two values by their bytes.
    fn cmp_element_bytes_fn(&self) -> (&'static str, Function) {
        let name: &'static str = "cmp_element_bytes";
        let signature: Signature = Signature::from(name)
            .with_receiver(Receiver::Borrowed)
            .with_param(Var::from(("other", "&Self")))
            .with_result(Self::ORDERING);
        (
            name,
            Function::from(signature).with_literal("Ord::cmp(self, other)"),
        )
    }

    /// Gets the expression that compares by each of the `terms` in turn.
    pub(crate) fn order_chain(&self, terms: &[String]) -> String {
        let Some((first, rest)) = terms.split_first() else {
            return format!("{}::Equal", Self::ORDERING);
        };
        let mut chain: String = first.clone();
        for term in rest {
            chain.push_str(".then_with(|| ");
            chain.push_str(term);
            chain.push(')');
        }
        chain
    }
}
