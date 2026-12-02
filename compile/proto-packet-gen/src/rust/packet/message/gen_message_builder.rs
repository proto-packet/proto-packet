use crate::rust::{
    Form, MessageContext, MessageFieldContext, RustGenerator, TypeDecContext, TypedField,
};
use code_gen::rust::{
    Access, Function, Struct as RustStruct, StructField as RustField, Var, WithAccess,
    WithAttributes, WithComments, WithDerives, WithGenerics, WithStructFields,
};
use code_gen::{Block, WithStatements};

impl RustGenerator {
    //! Message Builders

    /// Generates the code of the builder of the message into the `block`.
    pub(crate) fn gen_message_builder(&self, context: &MessageContext, block: &mut Block) {
        block.add_statement(self.gen_message_builder_dec(context));
        block.add_empty_line();
        let len_nested: Option<Function> = context.levels().is_counted().then(|| {
            let mut len: Function = self.gen_len_nested(Self::SOURCE_LEN_NESTED);
            self.add_message_builder_len(context, &mut len);
            len
        });
        let mut encoded_len: Function = self.gen_encoded_len("builder");
        if len_nested.is_some() {
            encoded_len.add_literal(self.len_with_levels());
        } else {
            self.add_message_builder_len(context, &mut encoded_len);
        }
        block.add_statement(self.gen_builder_encoding(
            context,
            encoded_len,
            self.message_builder_encode(context),
        ));
        block.add_empty_line();
        block.add_statement(self.gen_builder_source(context, len_nested));
    }

    /// Generates the declaration.
    ///
    /// # Note
    /// - Every field is an `Option`, since every field of a message is optional.
    /// - The default has no fields, & the `message` macro of the runtime fills them in.
    /// - The fields are public, so the builder is written as a struct with the fields it has.
    fn gen_message_builder_dec(&self, context: &MessageContext) -> RustStruct {
        let native: String = self.form_ident(context, Form::Native);
        let mut dec: RustStruct = RustStruct::from(self.form_ident(context, Form::Builder))
            .with_comment(format!(
                " The fields of a [{native}](super::{native}) as borrowed data, to encode without the native message."
            ))
            .with_comment("")
            .with_comment(" # Note")
            .with_comment(" - A field that is `None` is absent.");
        if context.is_builder_borrowed() {
            dec.add_generic(Self::BUILDER_LIFETIME);
        }
        dec.add_attribute("must_use");
        self.add_deprecated(&mut dec, context.is_deprecated());
        for derive in ["Copy", "Clone", "Debug", "Default"] {
            dec.add_derive(derive);
        }
        dec.set_access(Access::Public);
        for field in context.fields() {
            let builder_field: RustField = RustField::from(Var::from((
                field.ident(),
                self.builder_field_type(field, true),
            )))
            .with_comment(format!(" The `{}` field.", field.name()))
            .with_access(Access::Public);
            dec.add_field(self.with_deprecated(builder_field, field.is_deprecated()));
        }
        dec
    }

    /// Adds the statements that add up the fields that are present to the `len` function.
    ///
    /// # Note
    /// - The fields are counted first, as they are when they are written.
    /// - The count is only added up once where both functions are inlined.
    /// - A value of a fixed size is then added without a test of its field.
    /// - A field that is read & written with its levels has the levels left for it.
    /// - The levels left for a field are one less than the message has.
    fn add_message_builder_len(&self, context: &MessageContext, len: &mut Function) {
        if context.fields().is_empty() {
            len.add_literal("Ok(0)");
            return;
        }
        len.add_semi(format!(
            "let count: usize = {}",
            self.message_count_expression(context)
        ));
        len.add_semi(format!(
            "let mut len: {0}::MessageLen = {0}::MessageLen::with_count(count)",
            Self::SUPPORT
        ));
        for field in context.fields_by_tag() {
            let ident: &str = field.ident();
            len.add_semi(if self.is_nested_field(context, field) {
                format!(
                    "len.add_value_nested(self.{ident}.as_ref(), {})?",
                    Self::LEVELS_BELOW
                )
            } else {
                format!("len.add_value(self.{ident}.as_ref())?")
            });
        }
        len.add_literal("len.encoded_len()");
    }

    /// Generates the `encode_to_slice_unchecked` function, to encode the present fields.
    ///
    /// # Note
    /// - The fields are encoded in the order of their tag numbers.
    fn message_builder_encode(&self, context: &MessageContext) -> Function {
        if context.fields().is_empty() {
            return self
                .gen_encode_to_slice_unchecked("builder", "_target")
                .with_literal("0");
        }
        let mut encode: Function = self
            .gen_encode_to_slice_unchecked("builder", "target")
            .with_semi(format!(
                "let count: usize = {}",
                self.message_count_expression(context)
            ))
            .with_semi(format!(
                "let mut encoder: {0}::MessageEncoder<'_> = unsafe {{ {0}::MessageEncoder::new(target, count) }}",
                Self::SUPPORT
            ));
        let statements: Vec<String> = context
            .fields_by_tag()
            .into_iter()
            .map(|field: &MessageFieldContext| {
                format!(
                    "encoder.encode_field({}, self.{}.as_ref())",
                    self.tag_number_expression(field.tag_number()),
                    field.ident()
                )
            })
            .collect();
        self.add_unsafe_statements(&mut encode, statements);
        encode.with_literal("encoder.finish()")
    }
}
