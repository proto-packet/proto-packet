use crate::rust::{
    Form, RustGenerator, StructContext, StructFieldContext, TypeDecContext, TypedField,
};
use code_gen::rust::{
    Access, Enum, Function, ImplBlock, MatchCase, MatchStatement, Receiver, Signature, Var,
    WithAccess, WithAttributes, WithComments, WithFunctions, WithGenerics, WithReceiver,
    WithResult, WithVarParams,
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
        block.add_statement(
            self.gen_view_mut_from(
                context,
                format!("&'a mut super::{native}"),
                self.view_case_expression(Self::VIEW_NATIVE, "value")
                    .as_str(),
            ),
        );
        block.add_empty_line();
        block.add_statement(
            self.gen_view_mut_from(
                context,
                format!("super::{mut_ident}<'a>"),
                self.view_case_expression(Self::VIEW_ENCODED, "value")
                    .as_str(),
            ),
        );
        block.add_empty_line();
        block.add_statement(
            self.gen_view_mut_from(
                context,
                format!("&'a mut super::{buf}"),
                self.view_case_expression(Self::VIEW_ENCODED, "value.as_mut()")
                    .as_str(),
            ),
        );
        block.add_empty_line();
        block.add_statement(self.gen_view_mut_conversions(context));
        if context.has_header_fields() {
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
        self.add_type_attributes(&mut dec, context.is_deprecated(), &["Debug"]);
        dec
    }

    /// Generates the conversion from the `source` type, as the `expression` of the `value`.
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
            .with_attribute("inline")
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
    /// - The mut takes a borrow of a struct, an array or an optional value.
    /// - A native struct takes the value, and an encoded struct copies the value.
    /// - A boxed field is given as its `Box`, so a large value is never on the stack.
    /// - The view mut drops the previous value that the setter of a native struct returns.
    fn gen_view_mut_fields(&self, context: &StructContext) -> ImplBlock {
        let mut fields: ImplBlock =
            ImplBlock::from(self.view_mut_type(context)).with_comment(" Fields");
        for field in context.header_fields() {
            fields.add_function(self.gen_view_mut_setter(field));
        }
        for setter in self.gen_view_mut_element_setters(context) {
            fields.add_function(setter);
        }
        fields
    }

    /// Generates the setter of the `field` in the header.
    fn gen_view_mut_setter(&self, field: &StructFieldContext) -> Function {
        let setter: String = self.setter_ident(field);
        let signature: Signature = Signature::from(setter.as_str())
            .with_receiver(Receiver::BorrowedMut)
            .with_param(Var::from(("value", self.native_stored_type(field))));
        let argument: &str = match (self.is_getter_borrowed(field), field.is_optional()) {
            (true, false) => "&value",
            (true, true) if field.is_boxed() => "value.as_deref()",
            (true, true) => "value.as_ref()",
            (false, _) => "value",
        };
        let set: MatchStatement = MatchStatement::from("self")
            .with_match_case(
                MatchCase::from(format!("Self::{}(native)", Self::VIEW_NATIVE))
                    .with_semi(format!("let _ = native.{setter}(value)")),
            )
            .with_match_case(
                MatchCase::from(format!("Self::{}(encoded)", Self::VIEW_ENCODED))
                    .with_semi(format!("encoded.{setter}({argument})")),
            );
        self.gen_setter(field, signature).with_statement(set)
    }

    /// Gets the type of the view mut with an anonymous lifetime.
    fn view_mut_type(&self, context: &StructContext) -> String {
        format!("{}<'_>", self.form_ident(context, Form::ViewMut))
    }
}
