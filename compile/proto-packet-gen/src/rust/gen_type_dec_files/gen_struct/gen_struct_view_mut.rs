use crate::rust::{FieldKind, Form, RustGenerator, StructContext, TypedField};
use code_gen::rust::{
    Access, Enum, Function, ImplBlock, MatchCase, MatchStatement, Receiver, Signature, Var,
    WithAccess, WithAttributes, WithComments, WithDerives, WithFunctions, WithGenerics,
    WithReceiver, WithResult, WithVarParams,
};
use code_gen::{Block, WithStatements};

impl RustGenerator {
    //! Struct View Muts

    /// Generates the code of the view mut enum of the struct into the `block`.
    ///
    /// # Note
    /// - A view mut is a native struct or an encoded one. The buf is a view mut through the mut.
    pub(crate) fn gen_struct_view_mut(&self, context: &StructContext, block: &mut Block) {
        let native: String = self.form_ident(context, Form::Native);
        let mut_ident: String = self.form_ident(context, Form::Mut);
        let buf: String = self.form_ident(context, Form::Buf);

        block.add_statement(self.gen_view_mut_dec(context));
        block.add_empty_line();
        block.add_statement(self.gen_view_mut_from(
            context,
            format!("&'a mut super::{native}"),
            "Self::Native(value)",
        ));
        block.add_empty_line();
        block.add_statement(self.gen_view_mut_from(
            context,
            format!("super::{mut_ident}<'a>"),
            "Self::Encoded(value)",
        ));
        block.add_empty_line();
        block.add_statement(self.gen_view_mut_from(
            context,
            format!("&'a mut super::{buf}"),
            "Self::Encoded(value.as_mut())",
        ));
        block.add_empty_line();
        block.add_statement(self.gen_view_mut_conversions(context));
        if !context.header_fields().is_empty() {
            block.add_empty_line();
            block.add_statement(self.gen_view_mut_fields(context));
        }
    }

    /// Generates the declaration.
    fn gen_view_mut_dec(&self, context: &StructContext) -> Enum {
        let native: String = self.form_ident(context, Form::Native);
        let mut_ident: String = self.form_ident(context, Form::Mut);
        let mut dec: Enum = Enum::from(self.form_ident(context, Form::ViewMut))
            .with_comment(format!(
                " The fields of any form of [{native}](super::{native}) that can set them."
            ))
            .with_generic("'a")
            .with_case(self.view_case(
                " A native struct.",
                Self::VIEW_NATIVE,
                format!("&'a mut super::{native}"),
            ))
            .with_case(self.view_case(
                " An encoded struct.",
                Self::VIEW_ENCODED,
                format!("super::{mut_ident}<'a>"),
            ));
        dec.add_derive("Debug");
        dec.set_access(Access::Public);
        dec
    }

    /// Generates the conversion from the `source` type, which is the `expression` of the `value`.
    fn gen_view_mut_from(
        &self,
        context: &StructContext,
        source: String,
        expression: &str,
    ) -> ImplBlock {
        let view_mut: String = format!("{}<'a>", self.form_ident(context, Form::ViewMut));
        let signature: Signature = Signature::from("from")
            .with_param(Var::from(("value", source.as_str())))
            .with_result("Self");
        ImplBlock::from(view_mut)
            .with_generic("'a")
            .with_for_trait(format!("From<{source}>").as_str())
            .with_function(Function::from(signature).with_literal(expression))
    }

    /// Generates the impl block with the conversions.
    fn gen_view_mut_conversions(&self, context: &StructContext) -> ImplBlock {
        let view: String = self.form_ident(context, Form::View);
        let signature: Signature = Signature::from("as_view")
            .with_receiver(Receiver::Borrowed)
            .with_result(format!("super::{view}<'_>"));
        let as_view: Function = Function::from(signature)
            .with_comment(" Gets the view.")
            .with_attribute("must_use")
            .with_access(Access::Public)
            .with_statement(self.view_match(
                format!("super::{view}::{}(native)", Self::VIEW_NATIVE),
                format!("super::{view}::{}(encoded.as_ref())", Self::VIEW_ENCODED),
            ));
        ImplBlock::from(self.view_mut_type(context))
            .with_comment(" Conversions")
            .with_function(as_view)
    }

    /// Generates the impl block with the setters of the fields in the header.
    ///
    /// # Note
    /// - A field in the tail has no setter, since an encoded struct can't change its size.
    /// - A struct, an array or an optional value is set by value.
    /// - A native struct takes the value, & an encoded struct copies the value.
    /// - The setter of a native struct returns the previous value, which the view mut drops.
    fn gen_view_mut_fields(&self, context: &StructContext) -> ImplBlock {
        let mut fields: ImplBlock =
            ImplBlock::from(self.view_mut_type(context)).with_comment(" Fields");
        for field in context.header_fields() {
            let setter: String = self.setter_ident(field);
            let signature: Signature = Signature::from(setter.as_str())
                .with_receiver(Receiver::BorrowedMut)
                .with_param(Var::from(("value", field.rust_type().clone())));
            let (native, encoded): (String, String) = match (field.kind(), field.is_optional()) {
                (
                    FieldKind::Struct { .. } | FieldKind::Array { .. } | FieldKind::Element { .. },
                    false,
                ) => (
                    format!("let _ = native.{setter}(value)"),
                    format!("encoded.{setter}(&value)"),
                ),
                (
                    FieldKind::Struct { .. } | FieldKind::Array { .. } | FieldKind::Element { .. },
                    true,
                ) => (
                    format!("let _ = native.{setter}(value)"),
                    format!("encoded.{setter}(value.as_ref())"),
                ),
                _ => (
                    format!("let _ = native.{setter}(value)"),
                    format!("encoded.{setter}(value)"),
                ),
            };
            let set: MatchStatement = MatchStatement::from("self")
                .with_match_case(
                    MatchCase::from(format!("Self::{}(native)", Self::VIEW_NATIVE))
                        .with_semi(native),
                )
                .with_match_case(
                    MatchCase::from(format!("Self::{}(encoded)", Self::VIEW_ENCODED))
                        .with_semi(encoded),
                );
            let setter: Function = Function::from(signature)
                .with_comment(format!(" Sets the `{}` field.", field.name()))
                .with_access(Access::Public)
                .with_statement(set);
            fields.add_function(setter);
        }
        for setter in self.gen_view_mut_element_setters(context) {
            fields.add_function(setter);
        }
        fields
    }

    /// Gets the type of the view mut with an anonymous lifetime.
    fn view_mut_type(&self, context: &StructContext) -> String {
        format!("{}<'_>", self.form_ident(context, Form::ViewMut))
    }
}
