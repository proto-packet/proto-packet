use crate::rust::{FieldKind, Form, RustGenerator, TypeDecContext, TypedField};
use code_gen::WithStatements;
use code_gen::rust::{
    Access, Function, ImplBlock, Receiver, RustType, Signature, Var, WithAccess, WithComments,
    WithFunctions, WithReceiver, WithResult, WithVarParams,
};

impl RustGenerator {
    //! Equality

    /// Generates the impl of `PartialEq<other>` for the `target` type, with the `eq` `body`.
    ///
    /// # Note
    /// - The `other` type is borrowed by the `param` of `eq`.
    pub(crate) fn gen_partial_eq<T>(
        &self,
        target: T,
        other: &str,
        param: &str,
        body: &str,
    ) -> ImplBlock
    where
        T: Into<RustType>,
    {
        let signature: Signature = Signature::from("eq")
            .with_receiver(Receiver::Borrowed)
            .with_param(Var::from((param, format!("&{other}"))))
            .with_result("bool");
        ImplBlock::from(target)
            .with_for_trait(format!("PartialEq<{other}>").as_str())
            .with_function(Function::from(signature).with_literal(body))
    }
}

impl RustGenerator {
    //! Native Types

    /// Generates the equality of the native type and the buf.
    pub(crate) fn gen_native_eq_buf<C>(&self, context: &C) -> ImplBlock
    where
        C: TypeDecContext,
    {
        let buf: String = format!("super::{}", self.form_ident(context, Form::Buf));
        let native: String = self.form_ident(context, Form::Native);
        self.gen_partial_eq(native, buf.as_str(), "other", "*self == other.as_ref()")
    }

    /// Generates the impl block with the getter and the setters of the `field`.
    pub(crate) fn gen_native_field<C>(&self, context: &C, field: &C::Field) -> ImplBlock
    where
        C: TypeDecContext,
    {
        let mut block: ImplBlock = ImplBlock::from(self.form_ident(context, Form::Native))
            .with_comment(format!(" Field: `{}`", field.name()))
            .with_function(self.native_getter(field))
            .with_function(self.native_setter(field))
            .with_function(self.native_builder_setter(context, field));
        for setter in self.gen_native_element_setters(field) {
            block.add_function(setter);
        }
        block
    }

    /// Generates the getter of the `field` of the native type.
    ///
    /// # Note
    /// - A getter that calls `as_deref` isn't `const`. (see [Self::is_deref_getter])
    fn native_getter<F>(&self, field: &F) -> Function
    where
        F: TypedField,
    {
        let signature: Signature = Signature::from(self.getter_ident(field))
            .with_receiver(Receiver::Borrowed)
            .with_result(self.field_getter_type(field, Form::Native, ""));
        let value: String = format!("self.{}", field.ident());
        self.gen_field_getter(field, Form::Native, signature)
            .with_const(!self.is_deref_getter(field))
            .with_literal(self.field_borrowed_expression(field, value.as_str()))
    }

    /// Generates the setter of the `field` of the native type.
    ///
    /// # Note
    /// - A setter takes and returns the value as the native type holds it.
    /// - A boxed field is set from its `Box`, so a large value is never on the stack.
    fn native_setter<F>(&self, field: &F) -> Function
    where
        F: TypedField,
    {
        let stored: RustType = self.native_stored_type(field);
        let signature: Signature = Signature::from(self.setter_ident(field))
            .with_receiver(Receiver::BorrowedMut)
            .with_param(Var::from((field.ident(), stored.clone())))
            .with_result(stored);
        let setter: Function = Function::from(signature)
            .with_comment(format!(
                " Sets the `{}` field. Returns the previous value.",
                field.name()
            ))
            .with_access(Access::Public)
            .with_literal(format!(
                "std::mem::replace(&mut self.{0}, {0})",
                field.ident()
            ));
        self.with_deprecated(setter, field.is_deprecated())
    }

    /// Generates the builder setter of the `field` of the native type.
    ///
    /// # Note
    /// - A boxed field is set from its `Box`, as the setter sets it.
    fn native_builder_setter<C>(&self, context: &C, field: &C::Field) -> Function
    where
        C: TypeDecContext,
    {
        let ident: &str = field.ident();
        let signature: Signature = Signature::from(self.builder_ident(field))
            .with_receiver(Receiver::OwnedMut)
            .with_param(Var::from((ident, self.native_stored_type(field))))
            .with_result("Self");
        let setter: Function = Function::from(signature)
            .with_comment(format!(
                " Sets the `{}` field. Returns the {} itself.",
                field.name(),
                context.noun()
            ))
            .with_access(Access::Public)
            .with_semi(format!("self.{ident} = {ident}"))
            .with_literal("self");
        self.with_deprecated(setter, field.is_deprecated())
    }

    /// Gets the Rust type the native type holds the `field` as.
    ///
    /// # Note
    /// - A boxed field is a `Box` of its type, inside the `Option` if the field is optional.
    pub(crate) fn native_stored_type<F>(&self, field: &F) -> RustType
    where
        F: TypedField,
    {
        if !field.is_boxed() {
            return field.rust_type().clone();
        }
        let boxed: RustType = RustType::from(self.stored_value_type(field));
        if field.is_optional() {
            boxed.to_option()
        } else {
            boxed
        }
    }

    /// Gets the Rust type the native type holds the value of the `field` as, without its `Option`.
    ///
    /// # Note
    /// - The value of a boxed field is a `Box` of its type.
    pub(crate) fn stored_value_type<F>(&self, field: &F) -> String
    where
        F: TypedField,
    {
        if field.is_boxed() {
            format!("Box<{}>", field.value_type())
        } else {
            field.value_type().to_string()
        }
    }

    /// Gets the expression that compares the `field` of the native type with that of the ref.
    ///
    /// # Note
    /// - A field with a view is compared as views of the native value and the ref.
    /// - A struct or a collection has a view.
    /// - An optional value or a bitset is compared by its `Element` impl. (see [Self::element_eq])
    pub(crate) fn native_eq_ref_term<F>(&self, field: &F) -> String
    where
        F: TypedField,
    {
        let getter: String = self.getter_ident(field);
        if let FieldKind::Element { .. } = field.kind() {
            let (value, element): (String, String) =
                (format!("self.{getter}()"), format!("other.{getter}()"));
            return self.element_eq(field.is_optional(), value.as_str(), element.as_str());
        }
        let from: Option<(String, String)> = self.view_froms(field.kind());
        match (from, field.is_optional()) {
            (Some((native, encoded)), false) => {
                format!("{native}(self.{getter}()) == {encoded}(other.{getter}())")
            }
            (Some((native, encoded)), true) => {
                format!("self.{getter}().map({native}) == other.{getter}().map({encoded})")
            }
            (None, _) => format!("self.{getter}() == other.{getter}()"),
        }
    }

    /// Gets the expression that checks if the native `value` equals the encoded `element`.
    ///
    /// # Note
    /// - The `value` and the `element` are an `Option` if `is_optional`.
    /// - The type of the `Element` impl is inferred from the `value`, so it isn't named.
    /// - A named type can be long, and rustfmt can't break it.
    pub(crate) fn element_eq(&self, is_optional: bool, value: &str, element: &str) -> String {
        if is_optional {
            format!(
                "{}::eq_optional_elements({value}, {element})",
                Self::SUPPORT
            )
        } else {
            format!("{}::Element::eq_element({value}, {element})", Self::IO)
        }
    }
}
