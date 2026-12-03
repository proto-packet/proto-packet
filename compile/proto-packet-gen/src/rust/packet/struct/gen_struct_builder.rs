use crate::rust::{
    FieldKind, Form, RustGenerator, StructContext, StructFieldContext, TypeDecContext, TypedField,
};
use code_gen::rust::{
    Access, Function, Struct as RustStruct, StructField as RustField, Var, WithAccess,
    WithComments, WithGenerics, WithStructFields,
};
use code_gen::{Block, WithStatements};

impl RustGenerator {
    //! Struct Builders

    /// Generates the code of the builder of the struct into the `block`.
    ///
    /// # Note
    /// - The builder is written like the native struct, from its fields instead of the getters.
    /// - The builder of a struct whose native type is `Copy` is the native type.
    /// - A `Copy` native type is built as it is, without allocation.
    pub(crate) fn gen_struct_builder(&self, context: &StructContext, block: &mut Block) {
        if context.is_copy() {
            block.add_literal(self.gen_struct_builder_alias(context));
            return;
        }
        block.add_statement(self.gen_struct_builder_dec(context));
        block.add_empty_line();
        let value = |field: &StructFieldContext| self.builder_value_expression(field);
        let (encoded_len, len_nested): (Function, Option<Function>) =
            self.gen_struct_len_functions(context, "builder", value);
        let encode_unchecked: Function =
            self.struct_encode_to_slice_function(context, "builder", value);
        block.add_statement(self.gen_builder_encoding(context, encoded_len, encode_unchecked));
        block.add_empty_line();
        block.add_statement(self.gen_builder_source(context, len_nested));
    }

    /// Generates the type alias that makes the native struct the builder, since it is `Copy`.
    fn gen_struct_builder_alias(&self, context: &StructContext) -> String {
        let native: String = self.form_ident(context, Form::Native);
        let deprecated: &str = if context.is_deprecated() {
            "#[deprecated]\n"
        } else {
            ""
        };
        format!(
            "/// The builder of a [{native}](super::{native}).\n///\n/// # Note\n/// - The builder is the native struct, since it is `Copy`.\n{deprecated}pub type {} = super::{native};",
            self.form_ident(context, Form::Builder)
        )
    }

    /// Generates the declaration.
    ///
    /// # Note
    /// - The fields are public, so the builder is written as a struct with its fields.
    fn gen_struct_builder_dec(&self, context: &StructContext) -> RustStruct {
        let native: String = self.form_ident(context, Form::Native);
        let mut dec: RustStruct = RustStruct::from(self.form_ident(context, Form::Builder))
            .with_comment(format!(
                " The fields of a [{native}](super::{native}), to encode without the native struct."
            ));
        if context.is_builder_borrowed() {
            dec.add_generic(Self::BUILDER_LIFETIME);
        }
        self.add_type_attributes(
            &mut dec,
            context.is_deprecated(),
            &["Copy", "Clone", "Debug"],
        );
        for field in context.fields() {
            let builder_field: RustField = RustField::from(Var::from((
                field.ident(),
                self.builder_field_type(field, field.is_optional()),
            )))
            .with_comment(format!(" The `{}` field.", field.name()))
            .with_access(Access::Public);
            dec.add_field(self.with_deprecated(builder_field, field.is_deprecated()));
        }
        dec
    }

    /// Gets the expression of the `field` of a builder.
    ///
    /// # Note
    /// - The expression is what the getter of the native struct returns for the field.
    /// - A value or an enum is returned as it is.
    /// - Any other field is returned as a borrow, so a field that isn't one is borrowed here.
    fn builder_value_expression(&self, field: &StructFieldContext) -> String {
        let ident: &str = field.ident();
        let is_value: bool = matches!(field.kind(), FieldKind::Value | FieldKind::Enum);
        match (is_value || field.is_builder_borrow(), field.is_optional()) {
            (true, _) => format!("self.{ident}"),
            (false, false) => format!("&self.{ident}"),
            (false, true) => format!("self.{ident}.as_ref()"),
        }
    }
}
