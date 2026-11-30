use crate::rust::{Form, RustGenerator, TypeDecContext, TypedField};
use code_gen::rust::{
    Access, Enum, EnumCase, EnumFields, Function, ImplBlock, MatchCase, MatchStatement, Receiver,
    RustType, Signature, Var, WithAccess, WithComments, WithDerives, WithFunctions, WithGenerics,
    WithReceiver, WithResult, WithVarParams,
};
use code_gen::{Block, WithStatements};

impl RustGenerator {
    //! Constants

    /// The name of the variant with a native value.
    pub(crate) const VIEW_NATIVE: &str = "Native";

    /// The name of the variant with an encoded value.
    pub(crate) const VIEW_ENCODED: &str = "Encoded";
}

impl RustGenerator {
    //! Views

    /// Generates the code of the view enum of the type declaration into the `block`.
    ///
    /// # Note
    /// - A view is a native value or an encoded one. The mut & the buf are views through the ref.
    pub(crate) fn gen_view<C>(&self, context: &C, block: &mut Block)
    where
        C: TypeDecContext,
    {
        let native: String = self.form_ident(context, Form::Native);
        let ref_ident: String = self.form_ident(context, Form::Ref);
        let buf: String = self.form_ident(context, Form::Buf);
        let view: String = format!("{}<'_>", self.form_ident(context, Form::View));

        block.add_statement(self.gen_view_dec(context));
        block.add_empty_line();
        block.add_statement(self.gen_view_from(
            context,
            format!("&'a super::{native}"),
            "Self::Native(value)",
        ));
        block.add_empty_line();
        block.add_statement(self.gen_view_from(
            context,
            format!("super::{ref_ident}<'a>"),
            "Self::Encoded(value)",
        ));
        if context.forms().contains(&Form::Mut) {
            let mut_ident: String = self.form_ident(context, Form::Mut);
            block.add_empty_line();
            block.add_statement(self.gen_view_from(
                context,
                format!("&'a super::{mut_ident}<'_>"),
                "Self::Encoded(value.as_ref())",
            ));
        }
        block.add_empty_line();
        block.add_statement(self.gen_view_from(
            context,
            format!("&'a super::{buf}"),
            "Self::Encoded(value.as_ref())",
        ));
        block.add_empty_line();
        block.add_statement(self.gen_view_eq(context));
        block.add_empty_line();
        block.add_statement(ImplBlock::from(view.as_str()).with_for_trait("Eq"));
        if !context.fields().is_empty() {
            block.add_empty_line();
            block.add_statement(self.gen_view_fields(context));
        }
        block.add_empty_line();
        block.add_statement(self.gen_view_encoding(context));
    }

    /// Generates the declaration.
    fn gen_view_dec<C>(&self, context: &C) -> Enum
    where
        C: TypeDecContext,
    {
        let native: String = self.form_ident(context, Form::Native);
        let ref_ident: String = self.form_ident(context, Form::Ref);
        let mut dec: Enum = Enum::from(self.form_ident(context, Form::View))
            .with_comment(format!(
                " The fields of any form of [{native}](super::{native})."
            ))
            .with_generic("'a")
            .with_case(self.view_case(
                format!(" A native {}.", context.noun()).as_str(),
                Self::VIEW_NATIVE,
                format!("&'a super::{native}"),
            ))
            .with_case(self.view_case(
                format!(" An encoded {}.", context.noun()).as_str(),
                Self::VIEW_ENCODED,
                format!("super::{ref_ident}<'a>"),
            ));
        for derive in ["Copy", "Clone", "Debug"] {
            dec.add_derive(derive);
        }
        dec.set_access(Access::Public);
        dec
    }

    /// Generates the conversion from the `source` type, which is the `expression` of the `value`.
    fn gen_view_from<C>(&self, context: &C, source: String, expression: &str) -> ImplBlock
    where
        C: TypeDecContext,
    {
        let view: String = format!("{}<'a>", self.form_ident(context, Form::View));
        let signature: Signature = Signature::from("from")
            .with_param(Var::from(("value", source.as_str())))
            .with_result("Self");
        ImplBlock::from(view)
            .with_generic("'a")
            .with_for_trait(format!("From<{source}>").as_str())
            .with_function(Function::from(signature).with_literal(expression))
    }

    /// Generates the equality of two views.
    ///
    /// # Note
    /// - Two encoded values are equal if their bytes are, since a value has one encoding.
    fn gen_view_eq<C>(&self, context: &C) -> ImplBlock
    where
        C: TypeDecContext,
    {
        let view: String = format!("{}<'_>", self.form_ident(context, Form::View));
        let signature: Signature = Signature::from("eq")
            .with_receiver(Receiver::Borrowed)
            .with_param(Var::from(("other", "&Self")))
            .with_result("bool");
        let eq: MatchStatement = MatchStatement::from("(self, other)")
            .with_match_case(
                MatchCase::from("(Self::Native(a), Self::Native(b))").with_literal("a == b"),
            )
            .with_match_case(
                MatchCase::from(
                    "(Self::Native(a), Self::Encoded(b)) | (Self::Encoded(b), Self::Native(a))",
                )
                .with_literal("**a == *b"),
            )
            .with_match_case(
                MatchCase::from("(Self::Encoded(a), Self::Encoded(b))").with_literal("a == b"),
            );
        ImplBlock::from(view)
            .with_for_trait("PartialEq")
            .with_function(Function::from(signature).with_statement(eq))
    }

    /// Generates the impl block with the getters of the fields.
    ///
    /// # Note
    /// - A field that isn't `Copy` is borrowed for the lifetime of the view.
    /// - The getter of the native value is called through its type.
    /// - The view holds a borrow of a borrow of the native value.
    /// - A method call on the double borrow finds a trait method first. (ex: a field named `min`)
    fn gen_view_fields<C>(&self, context: &C) -> ImplBlock
    where
        C: TypeDecContext,
    {
        let native: String = self.form_ident(context, Form::Native);
        let view: String = format!("{}<'a>", self.form_ident(context, Form::View));
        let mut fields: ImplBlock = ImplBlock::from(view)
            .with_generic("'a")
            .with_comment(format!(" {}", context.fields_title()));
        for field in context.fields() {
            let getter: String = self.getter_ident(field);
            let signature: Signature = Signature::from(getter.as_str())
                .with_receiver(Receiver::Borrowed)
                .with_result(self.field_getter_type(field, Form::View, "'a"));
            let native_arm: String =
                self.view_getter_arm(field, format!("super::{native}::{getter}(native)"), true);
            let encoded_arm: String =
                self.view_getter_arm(field, format!("encoded.{getter}()"), false);
            fields.add_function(
                self.gen_field_getter(field, Form::View, signature)
                    .with_statement(self.view_match(native_arm, encoded_arm)),
            );
        }
        fields
    }

    /// Gets the expression of an arm of the getter of the `field`.
    ///
    /// # Note
    /// - The `value` is what the getter of the value in the arm returns.
    /// - The value in the arm is a native value if `is_native`.
    /// - A struct, a list, an array, a map or an optional value is returned as a view.
    /// - A field with a view is a native value in one arm & a ref in the other.
    pub(crate) fn view_getter_arm<F>(&self, field: &F, value: String, is_native: bool) -> String
    where
        F: TypedField,
    {
        match (self.view_from(field.kind(), is_native), field.is_optional()) {
            (Some(from), false) => format!("{from}({value})"),
            (Some(from), true) => format!("{value}.map({from})"),
            (None, _) => value,
        }
    }

    /// Generates the `Encoding` impl block, which encodes the value the view holds.
    ///
    /// # Note
    /// - Every form of a fixed-size type has its size.
    /// - A native value is encoded through the path of its type.
    /// - A field named like an encoding function can't be found first through the type path.
    fn gen_view_encoding<C>(&self, context: &C) -> ImplBlock
    where
        C: TypeDecContext,
    {
        let native: String = self.form_ident(context, Form::Native);
        let view: String = format!("{}<'_>", self.form_ident(context, Form::View));
        let noun: &str = context.noun();
        let encoded_len: Function = match context.fixed_size() {
            Some(size) => self
                .gen_encoded_len(noun)
                .with_literal(format!("Ok({size})")),
            None => self.gen_encoded_len(noun).with_statement(self.view_match(
                format!("super::{native}::encoded_len(native)"),
                "encoded.encoded_len()".to_string(),
            )),
        };
        let unchecked: Function = self
            .gen_encode_to_slice_unchecked(noun, "target")
            .with_statement(self.view_match(
                format!("unsafe {{ super::{native}::encode_to_slice_unchecked(native, target) }}"),
                "unsafe { encoded.encode_to_slice_unchecked(target) }".to_string(),
            ));
        self.gen_encoding(view, noun, encoded_len, unchecked)
    }
}

impl RustGenerator {
    //! View Variants

    /// Generates the variant with the `name`, the `comment` & the `value` type.
    pub(crate) fn view_case<T>(&self, comment: &str, name: &str, value: T) -> EnumCase
    where
        T: Into<RustType>,
    {
        EnumCase::from(name)
            .with_comment(comment)
            .with_fields(EnumFields::Unnamed(vec![value.into()]))
    }

    /// Generates the match of a view, with the expression of the `native` & the `encoded` value.
    pub(crate) fn view_match(&self, native: String, encoded: String) -> MatchStatement {
        MatchStatement::from("self")
            .with_match_case(
                MatchCase::from(format!("Self::{}(native)", Self::VIEW_NATIVE))
                    .with_literal(native),
            )
            .with_match_case(
                MatchCase::from(format!("Self::{}(encoded)", Self::VIEW_ENCODED))
                    .with_literal(encoded),
            )
    }
}
