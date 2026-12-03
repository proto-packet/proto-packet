use crate::rust::{Form, RustGenerator, TypeDecContext, TypedField};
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

    /// Generates the equality of the native type & the buf.
    pub(crate) fn gen_native_eq_buf<C>(&self, context: &C) -> ImplBlock
    where
        C: TypeDecContext,
    {
        let buf: String = format!("super::{}", self.form_ident(context, Form::Buf));
        let native: String = self.form_ident(context, Form::Native);
        self.gen_partial_eq(native, buf.as_str(), "other", "*self == other.as_ref()")
    }

    /// Generates the impl block with the getter & the setters of the `field`.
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
    /// - A setter takes & returns the value of a boxed field, not its `Box`.
    fn native_setter<F>(&self, field: &F) -> Function
    where
        F: TypedField,
    {
        let signature: Signature = Signature::from(self.setter_ident(field))
            .with_receiver(Receiver::BorrowedMut)
            .with_param(Var::from((field.ident(), field.rust_type().clone())))
            .with_result(field.rust_type().clone());
        let setter: Function = Function::from(signature)
            .with_comment(format!(
                " Sets the `{}` field. Returns the previous value.",
                field.name()
            ))
            .with_access(Access::Public)
            .with_literal(self.native_replace_expression(field));
        self.with_deprecated(setter, field.is_deprecated())
    }

    /// Generates the builder setter of the `field` of the native type.
    fn native_builder_setter<C>(&self, context: &C, field: &C::Field) -> Function
    where
        C: TypeDecContext,
    {
        let ident: &str = field.ident();
        let signature: Signature = Signature::from(self.builder_ident(field))
            .with_receiver(Receiver::OwnedMut)
            .with_param(Var::from((ident, field.rust_type().clone())))
            .with_result("Self");
        let setter: Function = Function::from(signature)
            .with_comment(format!(
                " Sets the `{}` field. Returns the {} itself.",
                field.name(),
                context.noun()
            ))
            .with_access(Access::Public)
            .with_semi(format!(
                "self.{ident} = {}",
                self.native_stored_expression(field, ident)
            ))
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

    /// Gets the expression of the `value` of the `field` as the native type holds it.
    pub(crate) fn native_stored_expression<F>(&self, field: &F, value: &str) -> String
    where
        F: TypedField,
    {
        match (field.is_boxed(), field.is_optional()) {
            (false, _) => value.to_string(),
            (true, false) => format!("Box::new({value})"),
            (true, true) => format!("{value}.map(Box::new)"),
        }
    }

    /// Gets the expression that replaces the `field` of the native type.
    ///
    /// # Note
    /// - The field is replaced with the parameter of its setter.
    /// - The expression gives the previous value.
    /// - A setter takes & returns the value of a boxed field, not its `Box`.
    fn native_replace_expression<F>(&self, field: &F) -> String
    where
        F: TypedField,
    {
        let ident: &str = field.ident();
        let replace: String = format!(
            "std::mem::replace(&mut self.{ident}, {})",
            self.native_stored_expression(field, ident)
        );
        match (field.is_boxed(), field.is_optional()) {
            (false, _) => replace,
            (true, false) => format!("*{replace}"),
            (true, true) => format!("{replace}.map(|value: Box<{}>| *value)", field.value_type()),
        }
    }

    /// Gets the expression that compares the `field` of the native type with that of the ref.
    ///
    /// # Note
    /// - A field with a view is compared as views of the native value & the ref.
    /// - A struct, a collection or an optional value has a view.
    pub(crate) fn native_eq_ref_term<F>(&self, field: &F) -> String
    where
        F: TypedField,
    {
        let getter: String = self.getter_ident(field);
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
}
