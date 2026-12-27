use crate::rust::{Form, RustGenerator, TypeDecContext, TypedField};
use code_gen::rust::{
    Enum, EnumCase, EnumFields, Function, ImplBlock, MatchCase, MatchStatement, Receiver, RustType,
    Signature, Var, WithAttributes, WithComments, WithFunctions, WithGenerics, WithReceiver,
    WithResult, WithVarParams,
};
use code_gen::{Block, WithStatements};

impl RustGenerator {
    //! Constants

    /// The name of the case with a native value.
    pub(crate) const VIEW_NATIVE: &str = "Native";

    /// The name of the case with an encoded value.
    pub(crate) const VIEW_ENCODED: &str = "Encoded";
}

impl RustGenerator {
    //! Views

    /// Generates the code of the view enum of the type declaration into the `block`.
    ///
    /// # Note
    /// - A view is a native value or an encoded one.
    /// - The mut and the buf are views through the ref.
    /// - The `checks` go with the getters, for the cases of a variant without a value.
    pub(crate) fn gen_view<C>(&self, context: &C, checks: Vec<Function>, block: &mut Block)
    where
        C: TypeDecContext,
    {
        let view: String = format!("{}<'_>", self.form_ident(context, Form::View));
        block.add_statement(self.gen_view_dec(context));
        for from in self.gen_view_froms(context) {
            block.add_empty_line();
            block.add_statement(from);
        }
        block.add_empty_line();
        block.add_statement(self.gen_view_eq(context));
        block.add_empty_line();
        block.add_statement(ImplBlock::from(view.as_str()).with_for_trait("Eq"));
        if !context.fields().is_empty() || !checks.is_empty() {
            block.add_empty_line();
            block.add_statement(self.gen_view_fields(context, checks));
        }
        block.add_empty_line();
        block.add_statement(self.gen_view_encoding(context));
        block.add_empty_line();
        block.add_statement(self.gen_view_source(context));
    }

    /// Generates the declaration.
    fn gen_view_dec<C>(&self, context: &C) -> Enum
    where
        C: TypeDecContext,
    {
        let native: String = self.form_ident(context, Form::Native);
        let ref_ident: String = self.form_ident(context, Form::Ref);
        let mut dec: Enum = Enum::from(self.form_ident(context, Form::View))
            .with_comment(format!(" Any form of [{native}](super::{native})."))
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
        self.add_type_attributes(
            &mut dec,
            context.is_deprecated(),
            &["Copy", "Clone", "Debug"],
        );
        dec
    }

    /// Generates the conversion from each form of the type, as a view of the form.
    fn gen_view_froms<C>(&self, context: &C) -> Vec<ImplBlock>
    where
        C: TypeDecContext,
    {
        let (native, encoded): (&str, &str) = (Self::VIEW_NATIVE, Self::VIEW_ENCODED);
        let mut froms: Vec<(String, String)> = vec![
            (
                format!("&'a super::{}", self.form_ident(context, Form::Native)),
                self.view_case_expression(native, "value"),
            ),
            (
                format!("super::{}<'a>", self.form_ident(context, Form::Ref)),
                self.view_case_expression(encoded, "value"),
            ),
        ];
        if self.has_writers() && context.forms().contains(&Form::Mut) {
            froms.push((
                format!("&'a super::{}<'_>", self.form_ident(context, Form::Mut)),
                self.view_case_expression(encoded, "value.as_ref()"),
            ));
        }
        if self.has_writers() {
            froms.push((
                format!("&'a super::{}", self.form_ident(context, Form::Buf)),
                self.view_case_expression(encoded, "value.as_ref()"),
            ));
        }
        froms
            .into_iter()
            .map(|(source, expression): (String, String)| {
                self.gen_view_from(context, source, expression.as_str())
            })
            .collect()
    }

    /// Gets the expression of the view `case` that holds the `value`. (ex: `Self::Native(value)`)
    pub(crate) fn view_case_expression(&self, case: &str, value: &str) -> String {
        format!("Self::{case}({value})")
    }

    /// Generates the conversion from the `source` type, as the `expression` of the `value`.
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
            .with_function(
                Function::from(signature)
                    .with_attribute("inline")
                    .with_literal(expression),
            )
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
        let native = |value: &str| self.view_case_expression(Self::VIEW_NATIVE, value);
        let encoded = |value: &str| self.view_case_expression(Self::VIEW_ENCODED, value);
        let eq: MatchStatement = MatchStatement::from("(self, other)")
            .with_match_case(
                MatchCase::from(format!("({}, {})", native("a"), native("b")))
                    .with_literal("a == b"),
            )
            .with_match_case(
                MatchCase::from(format!(
                    "({}, {}) | ({}, {})",
                    native("a"),
                    encoded("b"),
                    encoded("b"),
                    native("a")
                ))
                .with_literal("**a == *b"),
            )
            .with_match_case(
                MatchCase::from(format!("({}, {})", encoded("a"), encoded("b")))
                    .with_literal("a == b"),
            );
        ImplBlock::from(view)
            .with_for_trait("PartialEq")
            .with_function(Function::from(signature).with_statement(eq))
    }

    /// Generates the impl block with the getters of the fields, and the `checks`.
    ///
    /// # Note
    /// - A field that isn't `Copy` is borrowed for the lifetime of the view.
    /// - The getter of the native value is called through its type.
    /// - The view holds a borrow of a borrow of the native value.
    /// - A method call on the double borrow finds a trait method first. (ex: a field named `min`)
    fn gen_view_fields<C>(&self, context: &C, checks: Vec<Function>) -> ImplBlock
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
        for check in checks {
            fields.add_function(check);
        }
        fields
    }

    /// Gets the expression of an arm of the getter of the `field`.
    ///
    /// # Note
    /// - The `value` is what the getter of the value in the arm returns.
    /// - The value in the arm is a native value if `is_native`.
    /// - A struct, a list, an array, a set, a map or an optional value is returned as a view.
    /// - A field with a view is a native value in one arm and a ref in the other.
    fn view_getter_arm<F>(&self, field: &F, value: String, is_native: bool) -> String
    where
        F: TypedField,
    {
        match (self.view_from(field.kind(), is_native), field.is_optional()) {
            (Some(from), false) => format!("{from}({value})"),
            (Some(from), true) => format!("{value}.map({from})"),
            (None, _) => value,
        }
    }

    /// Generates the impl block with the encoding of the value the view holds.
    ///
    /// # Note
    /// - Every form of a fixed-size type has its size.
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
    //! View Cases

    /// Generates the case with the `name`, the `comment` and the `value` type.
    pub(crate) fn view_case<T>(&self, comment: &str, name: &str, value: T) -> EnumCase
    where
        T: Into<RustType>,
    {
        EnumCase::from(name)
            .with_comment(comment)
            .with_fields(EnumFields::Unnamed(vec![value.into()]))
    }

    /// Generates the match of a view, with the expression of the `native` and the `encoded` value.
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
