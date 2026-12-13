use crate::rust::{
    CaseContext, EmptyCaseContext, FieldKind, Form, RustGenerator, TypeDecContext, TypedField,
    VariantCaseContext, VariantContext,
};
use code_gen::rust::{
    Access, Function, ImplBlock, Receiver, Signature, Var, WithAccess, WithComments, WithFunctions,
    WithReceiver, WithVarParams,
};
use code_gen::{Block, WithStatements};

impl RustGenerator {
    //! Variant Bufs

    /// Generates the code of the buf form of the variant into the `block`.
    ///
    /// # Note
    /// - A setter writes the variant again, as the builder of its case.
    pub(crate) fn gen_variant_buf(&self, context: &VariantContext, block: &mut Block) {
        let buf: String = self.form_ident(context, Form::Buf);

        block.add_statement(self.gen_buf_dec(context));
        block.add_empty_line();
        block.add_statement(self.gen_buf_construction(context));
        block.add_empty_line();
        block.add_statement(self.gen_buf_try_from(context));
        block.add_empty_line();
        block.add_statement(self.gen_buf_eq_native(context));
        block.add_empty_line();
        block.add_statement(self.gen_buf_eq_ref(context));
        block.add_empty_line();
        block.add_statement(self.gen_buf_conversions(context));
        if !context.is_without_cases() {
            block.add_empty_line();
            block.add_statement(self.gen_variant_buf_cases(context));
        }
        block.add_empty_line();
        block.add_statement(self.gen_encoded_form_encoding(context, buf.as_str()));
        block.add_empty_line();
        block.add_statement(self.gen_buf_decoding(context));
        block.add_empty_line();
        block.add_statement(self.gen_encoded_form_source(context, buf.as_str()));
    }

    /// Generates the impl block of the buf with the setter of each case.
    ///
    /// # Note
    /// - A setter writes the variant again, with the case.
    fn gen_variant_buf_cases(&self, context: &VariantContext) -> ImplBlock {
        let mut cases: ImplBlock = ImplBlock::from(self.form_ident(context, Form::Buf))
            .with_comment(format!(" {}", context.fields_title()));
        for case in context.declared_cases() {
            cases.add_function(match case {
                CaseContext::Value(case) => self.gen_variant_buf_setter(context, case),
                CaseContext::Empty(case) => self.gen_variant_buf_empty_setter(case),
            });
        }
        cases
    }

    /// Generates the setter of the `case` of the buf.
    ///
    /// # Note
    /// - A setter takes what the getter of the native variant gives, as the setters of other bufs.
    /// - A struct, a message, a variant, a list, a set or a map is set from any source of it.
    fn gen_variant_buf_setter(
        &self,
        context: &VariantContext,
        case: &VariantCaseContext,
    ) -> Function {
        let signature: Signature = if self.is_source_setter(case) {
            self.source_setter_signature(self.case_setter_ident(case.rust_name()), case)
        } else {
            Signature::from(self.case_setter_ident(case.rust_name()))
                .with_receiver(Receiver::BorrowedMut)
                .with_param(Var::from((
                    "value",
                    self.field_value_getter_type(case, Form::Native, ""),
                )))
        };
        let value: String = match case.kind() {
            FieldKind::Value | FieldKind::Enum => "&value".to_string(),
            FieldKind::String
            | FieldKind::TypeDec { .. }
            | FieldKind::List { .. }
            | FieldKind::Array { .. }
            | FieldKind::Set { .. }
            | FieldKind::Map { .. }
            | FieldKind::Element { .. } => "value".to_string(),
        };
        self.gen_fallible_setter(context, case, signature)
            .with_literal(format!(
                "{}::set_case(&mut self.bytes, {}, {value})",
                Self::SUPPORT,
                self.tag_number_expression(case.tag_number())
            ))
    }

    /// Generates the setter of the `case` without a value of the buf.
    ///
    /// # Note
    /// - The variant is only the tag of the case, which fits the bytes the buf has.
    fn gen_variant_buf_empty_setter(&self, case: &EmptyCaseContext) -> Function {
        let signature: Signature = Signature::from(self.case_setter_ident(case.rust_name()))
            .with_receiver(Receiver::BorrowedMut);
        let setter: Function = Function::from(signature)
            .with_comment(format!(" Sets the `{}` case.", case.name()))
            .with_access(Access::Public)
            .with_literal(format!(
                "{}::set_empty_case(&mut self.bytes, {})",
                Self::SUPPORT,
                self.tag_number_expression(case.tag_number())
            ));
        self.with_deprecated(setter, case.is_deprecated())
    }
}
