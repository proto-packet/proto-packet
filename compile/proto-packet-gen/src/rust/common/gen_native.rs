use crate::rust::{FieldKind, Form, RustGenerator, TypeDecContext, TypedField};
use code_gen::WithStatements;
use code_gen::rust::{
    Access, Function, ImplBlock, Receiver, RustType, Signature, Var, WithAccess, WithComments,
    WithFunctions, WithReceiver, WithResult, WithVarParams,
};

impl RustGenerator {
    //! Native Types

    /// Generates the equality of the native type & the buf.
    pub(crate) fn gen_native_eq_buf<C>(&self, context: &C) -> ImplBlock
    where
        C: TypeDecContext,
    {
        let type_ident: String = self.form_ident(context, Form::Native);
        let buf: String = self.form_ident(context, Form::Buf);
        let signature: Signature = Signature::from("eq")
            .with_receiver(Receiver::Borrowed)
            .with_param(Var::from(("other", format!("&super::{buf}"))))
            .with_result("bool");
        ImplBlock::from(type_ident)
            .with_for_trait(format!("PartialEq<super::{buf}>").as_str())
            .with_function(Function::from(signature).with_literal("*self == other.as_ref()"))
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
    /// - The getter of an optional string, list or boxed field calls `as_deref`.
    /// - A getter that calls `as_deref` isn't `const`.
    fn native_getter<F>(&self, field: &F) -> Function
    where
        F: TypedField,
    {
        let signature: Signature = Signature::from(self.getter_ident(field))
            .with_receiver(Receiver::Borrowed)
            .with_result(self.field_getter_type(field, Form::Native, ""));
        let is_deref: bool =
            field.is_boxed() || matches!(field.kind(), FieldKind::String | FieldKind::List { .. });
        let value: String = format!("self.{}", field.ident());
        self.gen_field_getter(field, Form::Native, signature)
            .with_const(!(field.is_optional() && is_deref))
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
        let boxed: RustType = RustType::from(format!("Box<{}>", self.rust_type(field.type_tag())));
        if field.is_optional() {
            boxed.to_option()
        } else {
            boxed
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
    /// - A struct, list, array or map field is compared as views of the native value & the ref.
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
