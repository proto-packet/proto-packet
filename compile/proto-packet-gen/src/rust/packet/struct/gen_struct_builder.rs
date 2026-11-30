use crate::rust::{
    FieldKind, Form, RustGenerator, StructContext, StructFieldContext, TypeDecContext, TypedField,
};
use code_gen::rust::{
    Access, Function, Struct as RustStruct, StructField as RustField, Var, WithAccess,
    WithAttributes, WithComments, WithDerives, WithGenerics, WithStructFields,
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
        if self.is_native_copy(context) {
            let native: String = self.form_ident(context, Form::Native);
            block.add_literal(format!(
                "/// The builder of a [{native}](super::{native}), which is the native struct since it is\n/// `Copy`.\npub type {} = super::{native};",
                self.form_ident(context, Form::Builder)
            ));
            return;
        }
        block.add_statement(self.gen_struct_builder_dec(context));
        block.add_empty_line();
        let value = |field: &StructFieldContext| self.builder_value_expression(field);
        let len_nested: Option<Function> = context
            .levels()
            .is_counted()
            .then(|| self.gen_struct_len_nested(Self::SOURCE_LEN_NESTED, context, value));
        let encoded_len: Function =
            self.gen_encoded_len("builder")
                .with_literal(match len_nested {
                    Some(_) => self.builder_len_with_levels(),
                    None => self.struct_encoded_len(context, value),
                });
        let encode_unchecked: Function = self
            .struct_encode_to_slice_function(context, |field: &StructFieldContext| {
                self.builder_value_expression(field)
            });
        block.add_statement(self.gen_builder_encoding(context, encoded_len, encode_unchecked));
        for source in self.gen_builder_sources(context, len_nested) {
            block.add_empty_line();
            block.add_statement(source);
        }
    }

    /// Generates the declaration.
    ///
    /// # Note
    /// - The fields are public, so the builder is written as a struct with its fields.
    /// - An optional field is an `Option`, which is absent when it is `None`.
    /// - A struct without fields derives `Default`, like the native struct.
    fn gen_struct_builder_dec(&self, context: &StructContext) -> RustStruct {
        let native: String = self.form_ident(context, Form::Native);
        let mut dec: RustStruct = RustStruct::from(self.form_ident(context, Form::Builder))
            .with_comment(format!(
                " The fields of a [{native}](super::{native}) as borrowed data, which are encoded"
            ))
            .with_comment(" without the native struct.");
        if context.is_builder_borrowed() {
            dec.add_generic(Self::BUILDER_LIFETIME);
        }
        dec.add_attribute("must_use");
        if context.fields().is_empty() {
            for derive in ["Copy", "Clone", "Debug", "Default"] {
                dec.add_derive(derive);
            }
        } else {
            for derive in ["Copy", "Clone", "Debug"] {
                dec.add_derive(derive);
            }
        }
        dec.set_access(Access::Public);
        for field in context.fields() {
            let builder_field: RustField = RustField::from(Var::from((
                field.ident(),
                self.builder_field_type(field, field.is_optional()),
            )))
            .with_comment(format!(" The `{}` field.", field.name()))
            .with_access(Access::Public);
            dec.add_field(builder_field);
        }
        dec
    }

    /// Gets the expression of the `field` of a builder.
    ///
    /// # Note
    /// - The expression is what the getter of the native struct returns for the field.
    /// - The getter returns a value, or a borrow of text, of a builder or of a list.
    /// - A builder holds a struct, a message or a variant as its builder or as its native type.
    /// - A held struct, message or variant is borrowed here.
    /// - A boxed builder already is a borrow.
    /// - An optional value is borrowed here, as a borrow of an `Option` of its source.
    fn builder_value_expression(&self, field: &StructFieldContext) -> String {
        let ident: &str = field.ident();
        let is_held: bool = match field.kind() {
            FieldKind::Struct { .. } => !field.builder_type().starts_with('&'),
            FieldKind::Element { .. } => true,
            _ => false,
        };
        match (is_held, field.is_optional()) {
            (true, false) => format!("&self.{ident}"),
            (true, true) => format!("self.{ident}.as_ref()"),
            (false, _) => format!("self.{ident}"),
        }
    }
}
