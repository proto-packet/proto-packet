use crate::rust::{
    Form, MessageContext, MessageFieldContext, RustGenerator, TypeDecContext, TypedField,
};
use code_gen::rust::{
    Access, Function, ImplBlock, MatchCase, MatchStatement, Receiver, Signature,
    Struct as RustStruct, StructField as RustField, Var, WithAccess, WithAttributes, WithComments,
    WithDerives, WithFunctions, WithReceiver, WithResult, WithStructFields, WithUnsafeFlag,
    WithVarParams,
};
use code_gen::{Block, WithStatements};

impl RustGenerator {
    //! Native Messages

    /// Generates the code of the native form of the message into the `block`.
    pub(crate) fn gen_message_native(&self, context: &MessageContext, block: &mut Block) {
        let type_ident: String = self.form_ident(context, Form::Native);

        block.add_statement(self.gen_message_dec(context));
        block.add_empty_line();
        block.add_statement(self.gen_message_ord(context));
        block.add_empty_line();
        block.add_statement(self.gen_partial_ord(type_ident.clone()));
        block.add_empty_line();
        block.add_statement(self.gen_message_eq_ref(context));
        block.add_empty_line();
        block.add_statement(self.gen_native_eq_buf(context));
        for field in context.fields() {
            block.add_empty_line();
            block.add_statement(self.gen_native_field(context, field));
        }
        block.add_empty_line();
        block.add_statement(self.gen_message_unknown_fields(context));
        block.add_empty_line();
        let len_nested: Option<Function> = context.levels().is_counted().then(|| {
            let mut len: Function = self.gen_len_nested(Self::ELEMENT_LEN_NESTED);
            self.add_message_len(context, &mut len);
            len
        });
        block.add_statement(self.gen_encoding(
            type_ident.as_str(),
            context.noun(),
            self.gen_message_encoded_len(context, len_nested.is_some()),
            self.gen_message_encode_to_slice(context),
        ));
        block.add_empty_line();
        block.add_statement(self.gen_message_writes(context));
        block.add_empty_line();
        block.add_statement(self.gen_message_decoding(context));
        block.add_empty_line();
        block.add_statement(self.gen_element_by_bytes(context, len_nested, false));
        if self.is_serde() {
            self.add_message_serde(context, block);
        }
    }

    /// Generates the impl block with the getter of the unknown fields.
    fn gen_message_unknown_fields(&self, context: &MessageContext) -> ImplBlock {
        let signature: Signature = Signature::from(Self::UNKNOWN_FIELDS_GETTER)
            .with_receiver(Receiver::Borrowed)
            .with_result(format!("&{}::UnknownFields", Self::MESSAGE));
        let getter: Function = Function::from(signature)
            .with_comment(" Gets the fields the message type doesn't have, by their tag numbers.")
            .with_access(Access::Public)
            .with_const(true)
            .with_literal(format!("&self.{}", Self::UNKNOWN_FIELDS));
        ImplBlock::from(self.form_ident(context, Form::Native))
            .with_comment(" Unknown Fields")
            .with_function(getter)
    }

    /// Generates the declaration.
    ///
    /// # Note
    /// - Every field is in an `Option`, since every field of a message is optional.
    /// - The last field has the fields the message doesn't know, so they are written back.
    /// - The order isn't derived, since a message is ordered by its encoded bytes.
    fn gen_message_dec(&self, context: &MessageContext) -> RustStruct {
        let mut dec: RustStruct = RustStruct::from(self.form_ident(context, Form::Native));
        self.add_schema_docs(&mut dec, context.schema());
        dec.add_attribute("must_use");
        for derive in ["Clone", "Eq", "PartialEq", "Hash", "Debug", "Default"] {
            dec.add_derive(derive);
        }
        dec.set_access(Access::Public);
        for field in context.fields() {
            dec.add_field(RustField::from(Var::from((
                field.ident(),
                self.native_stored_type(field),
            ))));
        }
        dec.add_field(RustField::from(Var::from((
            Self::UNKNOWN_FIELDS,
            format!("{}::UnknownFields", Self::MESSAGE),
        ))));
        dec
    }

    /// Generates the `Ord` impl, which compares the encoded bytes of two messages.
    ///
    /// # Note
    /// - The messages aren't written to compare them.
    /// - Readers with different versions of a message can't agree on an order of its fields.
    /// - So the order of a message is the order of its bytes.
    /// - The bytes are compared from the lengths & the values of the fields.
    /// - Messages with a field that can't be encoded are compared by writing them.
    /// - Messages that can't be written are compared by their fields.
    /// - A field is compared through `Ord`, since a getter of the message can be named `cmp`.
    fn gen_message_ord(&self, context: &MessageContext) -> ImplBlock {
        let fields: Vec<&MessageFieldContext> = context.fields_by_tag();
        let signature: Signature = Signature::from("cmp")
            .with_receiver(Receiver::Borrowed)
            .with_param(Var::from(("other", "&Self")))
            .with_result(Self::ORDERING);
        let cmp: Function = if fields.is_empty() {
            Function::from(signature).with_literal(format!(
                "{}::cmp_messages(&[], (&[], &self.{1}), (&[], &other.{1}), |_: usize| {2}::Equal)",
                Self::MESSAGE,
                Self::UNKNOWN_FIELDS,
                Self::ORDERING
            ))
        } else {
            Function::from(signature)
                .with_semi(self.message_lens(&fields))
                .with_statement(self.message_cmp_by_bytes(context, &fields))
        };
        ImplBlock::from(self.form_ident(context, Form::Native))
            .with_for_trait("Ord")
            .with_function(cmp)
    }

    /// Gets the closure that gets the encoded lengths of the `fields` of a message.
    fn message_lens(&self, fields: &[&MessageFieldContext]) -> String {
        let lens: String = fields
            .iter()
            .map(|field: &&MessageFieldContext| {
                format!(
                    "{}::field_len({})?",
                    Self::MESSAGE,
                    self.message_field_value(field, "message")
                )
            })
            .collect::<Vec<String>>()
            .join(", ");
        format!(
            "let lens = |message: &Self| -> Result<[Option<usize>; {}], {}> {{ Ok([{lens}]) }}",
            fields.len(),
            Self::DECODE_ERROR
        )
    }

    /// Generates the match that compares two messages by the bytes of their `fields`.
    fn message_cmp_by_bytes(
        &self,
        context: &MessageContext,
        fields: &[&MessageFieldContext],
    ) -> MatchStatement {
        let tags: String = fields
            .iter()
            .map(|field: &&MessageFieldContext| field.tag_number().to_string())
            .collect::<Vec<String>>()
            .join(", ");
        let values: String = fields
            .iter()
            .enumerate()
            .map(|(index, field): (usize, &&MessageFieldContext)| {
                format!(
                    "{index} => {}::cmp_field_bytes({}, {}),",
                    Self::MESSAGE,
                    self.message_field_value(field, "self"),
                    self.message_field_value(field, "other")
                )
            })
            .collect();
        let values: String = format!("match index {{ {values} _ => {}::Equal, }}", Self::ORDERING);
        let unknown: String = format!("(&a, &self.{0}), (&b, &other.{0})", Self::UNKNOWN_FIELDS);
        MatchStatement::from("(lens(self), lens(other))")
            .with_match_case(MatchCase::from("(Ok(a), Ok(b))").with_literal(format!(
                "{}::cmp_messages(&[{tags}], {unknown}, |index: usize| {values})",
                Self::MESSAGE
            )))
            .with_match_case(MatchCase::from("_").with_literal(format!(
                "{}::cmp_encoded(self, other).unwrap_or_else(|| {})",
                Self::IO,
                self.message_cmp_by_fields(context)
            )))
    }

    /// Gets the expression that compares two messages by their fields & their unknown fields.
    fn message_cmp_by_fields(&self, context: &MessageContext) -> String {
        let mut idents: Vec<&str> = context
            .fields()
            .iter()
            .map(|field: &MessageFieldContext| field.ident())
            .collect();
        idents.push(Self::UNKNOWN_FIELDS);
        idents
            .into_iter()
            .enumerate()
            .map(|(index, ident): (usize, &str)| {
                let term: String = format!("Ord::cmp(&self.{ident}, &other.{ident})");
                if index == 0 {
                    term
                } else {
                    format!(".then_with(|| {term})")
                }
            })
            .collect()
    }

    /// Gets the expression of the value of the `field` of the `message`, as an `Option` of a ref.
    fn message_field_value(&self, field: &MessageFieldContext, message: &str) -> String {
        let borrow: &str = if field.is_boxed() {
            "as_deref"
        } else {
            "as_ref"
        };
        format!("{message}.{}.{borrow}()", field.ident())
    }

    /// Generates the equality of the native message & the ref, which compares each field.
    ///
    /// # Note
    /// - The unknown fields are compared to the fields of the ref that the type doesn't have.
    fn gen_message_eq_ref(&self, context: &MessageContext) -> ImplBlock {
        let type_ident: String = self.form_ident(context, Form::Native);
        let ref_ident: String = self.form_ident(context, Form::Ref);
        let mut terms: Vec<String> = context
            .fields()
            .iter()
            .map(|field: &MessageFieldContext| self.native_eq_ref_term(field))
            .collect();
        terms.push(format!(
            "self.{}.is_unknown_of(other.as_message(), &[{}])",
            Self::UNKNOWN_FIELDS,
            self.tag_numbers(context).join(", ")
        ));
        let signature: Signature = Signature::from("eq")
            .with_receiver(Receiver::Borrowed)
            .with_param(Var::from(("other", format!("&super::{ref_ident}<'_>"))))
            .with_result("bool");
        ImplBlock::from(type_ident)
            .with_for_trait(format!("PartialEq<super::{ref_ident}<'_>>").as_str())
            .with_function(Function::from(signature).with_literal(terms.join(" && ")))
    }

    /// Gets the tag number of each field of the message, from smallest to largest.
    fn tag_numbers(&self, context: &MessageContext) -> Vec<String> {
        context
            .fields_by_tag()
            .into_iter()
            .map(|field: &MessageFieldContext| field.tag_number().to_string())
            .collect()
    }

    /// Gets the expression of the `field` of the native message, as an `Option` of a borrow.
    fn message_value_expression(&self, field: &MessageFieldContext) -> String {
        if field.is_boxed() {
            format!("self.{}.as_deref()", field.ident())
        } else {
            format!("self.{}.as_ref()", field.ident())
        }
    }

    /// Gets the expression of the count of the fields of the type that the message has.
    pub(crate) fn message_count_expression(&self, context: &MessageContext) -> String {
        let count: Vec<String> = context
            .fields()
            .iter()
            .map(|field: &MessageFieldContext| {
                format!("usize::from(self.{}.is_some())", field.ident())
            })
            .collect();
        if count.is_empty() {
            "0".to_string()
        } else {
            count.join(" + ")
        }
    }

    /// Generates the function that gets the encoded length, which adds up the present fields.
    ///
    /// # Note
    /// - A message that counts its levels adds up its fields where it has the levels left for it.
    /// - A message that nothing holds has every level left.
    fn gen_message_encoded_len(&self, context: &MessageContext, is_counted: bool) -> Function {
        let mut encoded_len: Function = self.gen_encoded_len(context.noun());
        if is_counted {
            encoded_len.add_literal(self.native_len_with_levels());
        } else {
            self.add_message_len(context, &mut encoded_len);
        }
        encoded_len
    }

    /// Adds the statements that add up the fields that are present to the `len` function.
    ///
    /// # Note
    /// - Each field is tested & added on its own.
    /// - The length of a builder counts the fields first instead.
    /// - Counting the fields first is only faster where the length is inlined with the writes.
    /// - The length of a native message isn't inlined with the writes.
    /// - A field that is read & written with its levels has the levels left for it.
    /// - The levels left for a field are one less than the message has.
    fn add_message_len(&self, context: &MessageContext, len: &mut Function) {
        len.add_semi(format!(
            "let mut len: {0}::MessageLen = {0}::MessageLen::default()",
            Self::MESSAGE
        ));
        for field in context.fields_by_tag() {
            let value: String = self.message_value_expression(field);
            len.add_semi(if self.is_nested_field(context, field) {
                format!("len.add_field_nested({value}, {})?", Self::LEVELS_BELOW)
            } else {
                format!("len.add_field({value})?")
            });
        }
        len.add_semi(format!(
            "len.add_unknown_fields(&self.{})",
            Self::UNKNOWN_FIELDS
        ));
        len.add_literal("len.encoded_len()");
    }

    /// Generates the impl block with the functions that encode the fields of the message.
    ///
    /// # Note
    /// - The function that encodes the message calls the functions of the block.
    /// - One function encodes the fields with an encoder.
    /// - The encoder function is always inlined, for an encoder with or without unknown fields.
    /// - A message without unknown fields, which most are, has no test for them.
    /// - The encoder puts each field the message doesn't know where its tag number goes.
    /// - The encoder of a message without fields isn't changed before it is finished.
    fn gen_message_writes(&self, context: &MessageContext) -> ImplBlock {
        ImplBlock::from(self.form_ident(context, Form::Native))
            .with_comment(" Field Encoding")
            .with_function(self.gen_encode_fields(context))
            .with_function(self.gen_encode_unknown_fields())
    }

    /// Generates the function that encodes the fields of a message with an encoder.
    fn gen_encode_fields(&self, context: &MessageContext) -> Function {
        let encoder: &str = if context.fields().is_empty() {
            "encoder"
        } else {
            "mut encoder"
        };
        let mut encode_fields: Function = Function::from(
            Signature::from(Self::ENCODE_FIELDS)
                .with_unsafe(true)
                .with_receiver(Receiver::Borrowed)
                .with_param(Var::from((
                    encoder,
                    format!("{}::MessageEncoder<'_>", Self::MESSAGE),
                )))
                .with_result("usize"),
        )
        .with_comment(" Encodes the fields with the `encoder`. Returns the length of the message.")
        .with_comment("")
        .with_comment(" # Safety")
        .with_comment(" The `encoder` must be of the count of the fields that are encoded.")
        .with_attribute("inline(always)");
        let statements: Vec<String> = context
            .fields_by_tag()
            .into_iter()
            .map(|field: &MessageFieldContext| {
                format!(
                    "encoder.encode_field({}, {})",
                    field.tag_number(),
                    self.message_value_expression(field)
                )
            })
            .collect();
        self.add_unsafe_statements(&mut encode_fields, statements);
        encode_fields.with_literal("encoder.finish()")
    }

    /// Generates the function that encodes a message with its unknown fields.
    fn gen_encode_unknown_fields(&self) -> Function {
        Function::from(
            Signature::from(Self::ENCODE_UNKNOWN_FIELDS)
                .with_unsafe(true)
                .with_receiver(Receiver::Borrowed)
                .with_param(Var::from(("target", "&mut [u8]")))
                .with_param(Var::from(("count", "usize")))
                .with_result("usize"),
        )
        .with_comment(" Encodes the message with its unknown fields to the `target`, where the")
        .with_comment(" `count` is of the fields it knows. Returns the length of the message.")
        .with_comment("")
        .with_comment(" # Safety")
        .with_comment(" The encoded message must be within the `target`.")
        .with_attribute("cold")
        .with_attribute("inline(never)")
        .with_semi(format!(
            "let count: usize = count + self.{}.len()",
            Self::UNKNOWN_FIELDS
        ))
        .with_literal(format!(
            "unsafe {{ self.{}({}::MessageEncoder::with_unknown_fields(target, count, &self.{})) }}",
            Self::ENCODE_FIELDS,
            Self::MESSAGE,
            Self::UNKNOWN_FIELDS
        ))
    }

    /// Generates the function that encodes the present fields, without checking the target.
    ///
    /// # Note
    /// - The fields are encoded in the order of their tag numbers.
    /// - The count of the fields is added up first, since it is encoded before the fields.
    /// - A message with unknown fields is encoded by a function of its own, which isn't inlined.
    fn gen_message_encode_to_slice(&self, context: &MessageContext) -> Function {
        self.gen_encode_to_slice_unchecked(context.noun(), "target")
            .with_semi(format!(
                "let count: usize = {}",
                self.message_count_expression(context)
            ))
            .with_literal(format!(
                "if self.{0}.is_empty() {{ unsafe {{ self.{1}({2}::MessageEncoder::new(target, count)) }} }} else {{ unsafe {{ self.{3}(target, count) }} }}",
                Self::UNKNOWN_FIELDS,
                Self::ENCODE_FIELDS,
                Self::MESSAGE,
                Self::ENCODE_UNKNOWN_FIELDS
            ))
    }

    /// Generates the impl block with the decoding.
    ///
    /// # Note
    /// - A message mostly doesn't have all the fields of its type.
    /// - The fields a message has are decoded in one pass, in the order they are stored.
    /// - The work of the pass is for the fields that are there, not for the ones the type has.
    /// - A message with at least three of every four fields of its type is decoded by tag number.
    /// - Most fields of a mostly full message are where they are looked for first.
    /// - A lookup that finds its field where it looks first is faster than the pass.
    /// - A message with half of its fields is already faster by the pass.
    /// - A field with a tag number the message doesn't have is kept as its bytes.
    /// - The pass creates its message through `Default`, since a getter can be named `default`.
    /// - The test for a message with one field is that it isn't empty.
    /// - Clippy lints a length that is compared to one.
    fn gen_message_decoding(&self, context: &MessageContext) -> ImplBlock {
        let ref_ident: String = self.form_ident(context, Form::Ref);
        let decode_from_slice: Function = self.gen_decode_from_slice(
            context.noun(),
            format!("Ok(super::{ref_ident}::new(bytes)?.decode())"),
        );
        let signature: Signature = Signature::from("decode_unchecked")
            .with_unsafe(true)
            .with_param(Var::from(("bytes", "&[u8]")))
            .with_result("Self");
        let mut decode_unchecked: Function = Function::from(signature)
            .with_comment(" Decodes the message from the `bytes`, without validating them.")
            .with_comment("")
            .with_comment(" # Safety")
            .with_comment(" The `bytes` must be a valid encoding.")
            .with_access(Access::Public)
            .with_semi(format!(
                "let fields: {0}::MessageRef<'_> = unsafe {{ {0}::MessageRef::new_unchecked(bytes) }}",
                Self::MESSAGE
            ));
        if !context.fields().is_empty() {
            let least: usize = (3 * context.fields().len()).div_ceil(4);
            let is_mostly_full: String = if least == 1 {
                "!fields.is_empty()".to_string()
            } else {
                format!("fields.len() >= {least}")
            };
            decode_unchecked.add_literal(format!(
                "if {is_mostly_full} {{ return unsafe {{ Self::{}(fields) }}; }}",
                Self::DECODE_BY_TAG
            ));
        }
        decode_unchecked.add_semi("let mut message: Self = <Self as Default>::default()");
        decode_unchecked.add_literal(self.message_decode_pass(context));
        decode_unchecked.add_literal("message");

        let mut decoding: ImplBlock = ImplBlock::from(self.form_ident(context, Form::Native))
            .with_comment(" Decoding")
            .with_function(decode_from_slice)
            .with_function(decode_unchecked);
        if !context.fields().is_empty() {
            decoding.add_function(self.gen_message_decode_by_tag(context));
        }
        decoding
    }

    /// Gets the statement that decodes the `fields` of an encoded message into the `message`.
    ///
    /// # Note
    /// - The statement is one pass over the fields.
    fn message_decode_pass(&self, context: &MessageContext) -> String {
        let keep: String = format!(
            "unsafe {{ message.{}.add_unchecked(field) }}",
            Self::UNKNOWN_FIELDS
        );
        if context.fields().is_empty() {
            return format!("for field in fields {{ {keep}; }}");
        }
        let arms: String = context
            .fields_by_tag()
            .into_iter()
            .map(|field: &MessageFieldContext| {
                let decode: &str = if field.is_boxed() {
                    "decode_boxed_unchecked"
                } else {
                    "decode_unchecked"
                };
                let value: String =
                    format!("unsafe {{ field.{decode}::<{}>() }}", field.value_type());
                format!(
                    "{} => message.{} = Some({value}),",
                    field.tag_number(),
                    field.ident()
                )
            })
            .collect();
        format!("for field in fields {{ match field.tag() {{ {arms} _ => {keep}, }} }}")
    }

    /// Generates the function that decodes each field of a message by its tag number.
    ///
    /// # Note
    /// - The function decodes a message with most of the fields of its type.
    /// - The fields are written in the order of their tag numbers.
    /// - The fields are read in the order they are stored.
    /// - A message with a field that isn't decoded has fields its type doesn't have instead.
    /// - The fields a type doesn't have are kept as their bytes.
    fn gen_message_decode_by_tag(&self, context: &MessageContext) -> Function {
        let mut fields: Vec<String> = context
            .fields_by_tag()
            .into_iter()
            .map(|field: &MessageFieldContext| {
                let decode: &str = if field.is_boxed() {
                    "decode_boxed_unchecked"
                } else {
                    "decode_unchecked"
                };
                let value: String = format!(
                    "unsafe {{ fields.{decode}::<{}>({}, {}) }}",
                    field.value_type(),
                    field.tag_number(),
                    field.tag_index()
                );
                format!("{}: {value}", field.ident())
            })
            .collect();
        fields.push(format!(
            "{}: {}::UnknownFields::default()",
            Self::UNKNOWN_FIELDS,
            Self::MESSAGE
        ));
        let count: Vec<String> = context
            .fields()
            .iter()
            .map(|field: &MessageFieldContext| {
                format!("usize::from(message.{}.is_some())", field.ident())
            })
            .collect();
        let keep: String = format!(
            "if fields.len() != {} {{ message.{} = unsafe {{ {}::UnknownFields::decode_unchecked(fields, &[{}]) }}; }}",
            count.join(" + "),
            Self::UNKNOWN_FIELDS,
            Self::MESSAGE,
            self.tag_numbers(context).join(", ")
        );
        Function::from(
            Signature::from(Self::DECODE_BY_TAG)
                .with_unsafe(true)
                .with_param(Var::from((
                    "fields",
                    format!("{}::MessageRef<'_>", Self::MESSAGE),
                )))
                .with_result("Self"),
        )
        .with_comment(" Decodes the `fields` of a message with most of the fields of its type.")
        .with_comment("")
        .with_comment(" # Safety")
        .with_comment(" The `fields` must be a valid encoding.")
        .with_attribute("inline")
        .with_semi(format!(
            "let mut message: Self = Self {{ {} }}",
            fields.join(", ")
        ))
        .with_literal(keep)
        .with_literal("message")
    }
}
