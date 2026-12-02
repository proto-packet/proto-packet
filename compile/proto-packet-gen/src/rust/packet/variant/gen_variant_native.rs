use crate::rust::{
    FieldKind, Form, RustGenerator, TypeDecContext, TypedField, VariantCaseContext, VariantContext,
};
use code_gen::rust::{
    Access, Enum as RustEnum, EnumCase as RustCase, EnumFields, Function, ImplBlock, MatchCase,
    MatchStatement, Receiver, Signature, Var, WithAccess, WithAttributes, WithComments,
    WithDerives, WithFunctions, WithReceiver, WithResult, WithUnsafeFlag, WithVarParams,
};
use code_gen::{Block, WithStatements};

impl RustGenerator {
    //! Native Variants

    /// Generates the code of the native form of the variant into the `block`.
    pub(crate) fn gen_variant_native(&self, context: &VariantContext, block: &mut Block) {
        let type_ident: String = self.form_ident(context, Form::Native);

        block.add_statement(self.gen_variant_dec(context));
        block.add_empty_line();
        block.add_literal(self.gen_variant_unrecognized_mod());
        block.add_empty_line();
        block.add_statement(self.gen_variant_ord(context));
        block.add_empty_line();
        block.add_statement(self.gen_partial_ord(type_ident.clone()));
        block.add_empty_line();
        block.add_statement(self.gen_variant_eq_ref(context));
        block.add_empty_line();
        block.add_statement(self.gen_native_eq_buf(context));
        block.add_empty_line();
        block.add_statement(self.gen_variant_cases(context));
        block.add_empty_line();
        let len_nested: Option<Function> = context.levels().is_counted().then(|| {
            self.gen_len_nested(Self::SOURCE_LEN_NESTED)
                .with_statement(self.variant_len_match(context))
        });
        block.add_statement(self.gen_encoding(
            type_ident.as_str(),
            context.noun(),
            self.gen_variant_encoded_len(context, len_nested.is_some()),
            self.gen_variant_encode_to_slice(context),
        ));
        block.add_empty_line();
        block.add_statement(self.gen_variant_decoding(context));
        block.add_empty_line();
        let [source, element]: [ImplBlock; 2] =
            self.gen_element_by_bytes(context, len_nested, true);
        block.add_statement(source);
        block.add_empty_line();
        block.add_statement(element);
        if self.is_serde() {
            self.add_variant_serde(context, block);
        }
    }

    /// Generates the declaration, as an enum with a case for each case of the variant.
    ///
    /// # Note
    /// - The first case is for the cases the variant doesn't have.
    /// - An unrecognized case is kept & written back unchanged.
    /// - A boxed case holds its value in a `Box`, & a case without a value is a unit case.
    /// - The order isn't derived, since a variant is ordered by its encoded bytes.
    fn gen_variant_dec(&self, context: &VariantContext) -> RustEnum {
        let mut dec: RustEnum = RustEnum::from(self.form_ident(context, Form::Native));
        self.add_schema_docs(&mut dec, context.schema());
        dec.add_attribute("must_use");
        self.add_deprecated(&mut dec, context.is_deprecated());
        for derive in ["Clone", "Eq", "PartialEq", "Hash", "Debug"] {
            dec.add_derive(derive);
        }
        dec.set_access(Access::Public);
        dec.add_case(
            RustCase::from(Self::UNRECOGNIZED)
                .with_comment(" An unrecognized case.")
                .with_fields(EnumFields::Unnamed(vec![
                    format!("{}::UnrecognizedCase", Self::UNRECOGNIZED_MOD).into(),
                ])),
        );
        for case in self.gen_enum_cases(context, |case: &VariantCaseContext| {
            self.case_stored_type(case)
        }) {
            dec.add_case(case);
        }
        dec
    }

    /// Generates the private module with what an unrecognized case holds.
    ///
    /// # Note
    /// - An unrecognized case holds its tag number & the bytes of its value.
    fn gen_variant_unrecognized_mod(&self) -> String {
        let lines: Vec<String> = vec![
            "/// The tag number & the bytes of the value of an unrecognized case.".to_string(),
            "#[must_use]".to_string(),
            "#[derive(Clone, Eq, PartialEq, Hash, Debug)]".to_string(),
            "pub struct UnrecognizedCase {".to_string(),
            format!("pub(super) tag_number: {},", Self::TAG_NUMBER),
            "pub(super) value: Vec<u8>,".to_string(),
            "}".to_string(),
            String::default(),
            "impl UnrecognizedCase {".to_string(),
            "//! Properties".to_string(),
            String::default(),
            "/// Gets the tag number.".to_string(),
            "#[must_use]".to_string(),
            format!("pub const fn tag_number(&self) -> {} {{", Self::TAG_NUMBER),
            "self.tag_number".to_string(),
            "}".to_string(),
            String::default(),
            "/// Gets the bytes of the value.".to_string(),
            "#[must_use]".to_string(),
            "pub fn value(&self) -> &[u8] {".to_string(),
            "self.value.as_slice()".to_string(),
            "}".to_string(),
            "}".to_string(),
        ];
        self.gen_unrecognized_mod(lines.as_slice())
    }

    /// Gets the pattern of the unrecognized case with the `binding` of what it holds.
    fn unrecognized_pattern(&self, binding: &str) -> String {
        format!("Self::{}({binding})", Self::UNRECOGNIZED)
    }

    /// Gets the pattern of the `case` with the `binding` of its value.
    fn case_pattern(&self, case: &VariantCaseContext, binding: &str) -> String {
        format!("Self::{}({binding})", case.case_ident())
    }

    /// Gets the Rust type the native variant holds the value of the `case` as.
    ///
    /// # Note
    /// - The value of a boxed case is a `Box` of its type.
    fn case_stored_type(&self, case: &VariantCaseContext) -> String {
        if case.is_boxed() {
            format!("Box<{}>", case.value_type())
        } else {
            case.value_type().to_string()
        }
    }

    /// Gets the expression that borrows the value of the `case` as its type.
    ///
    /// # Note
    /// - The `value` borrows what the case holds.
    fn case_element_expression(&self, case: &VariantCaseContext, value: &str) -> String {
        if case.is_boxed() {
            format!("&**{value}")
        } else {
            value.to_string()
        }
    }

    /// Gets the expression the getter of a native variant returns for the `case`.
    ///
    /// # Note
    /// - The `value` borrows what the case holds.
    /// - A boxed case is borrowed as its value, so the `Box` is hidden.
    fn case_borrowed_expression(&self, case: &VariantCaseContext, value: &str) -> String {
        if case.is_boxed() {
            return format!("&**{value}");
        }
        match case.kind() {
            FieldKind::Value | FieldKind::Enum => format!("*{value}"),
            FieldKind::String => format!("{value}.as_str()"),
            FieldKind::List { .. } => format!("{value}.as_slice()"),
            FieldKind::TypeDec { .. }
            | FieldKind::Array { .. }
            | FieldKind::Set { .. }
            | FieldKind::Map { .. }
            | FieldKind::Element { .. } => value.to_string(),
        }
    }

    /// Generates the `Ord` impl, by the encoded bytes of the variants.
    ///
    /// # Note
    /// - The variants aren't written to compare their bytes.
    /// - Two readers with different versions of a variant can't agree on an order of its cases.
    /// - The order of a variant is the order of its bytes.
    /// - The bytes of a variant are its tag number & then its value.
    /// - Two values of a case are compared by their bytes, & two cases by their tag numbers.
    /// - A case without a value has no bytes to compare.
    fn gen_variant_ord(&self, context: &VariantContext) -> ImplBlock {
        let cmp_tags = |a: &str, b: &str| format!("{}::cmp_tags({a}, {b})", Self::SUPPORT);
        let mut by_cases: MatchStatement = MatchStatement::from("(self, other)").with_match_case(
            MatchCase::from(format!(
                "({}, {})",
                self.unrecognized_pattern("a"),
                self.unrecognized_pattern("b")
            ))
            .with_literal(format!(
                "{}.then_with(|| Ord::cmp(&a.value, &b.value))",
                cmp_tags("a.tag_number", "b.tag_number")
            )),
        );
        for case in context.fields() {
            by_cases.add_match_case(
                MatchCase::from(format!(
                    "({}, {})",
                    self.case_pattern(case, "a"),
                    self.case_pattern(case, "b")
                ))
                .with_literal(format!(
                    "<{} as {}::Element>::cmp_element_bytes(a, b)",
                    case.value_type(),
                    Self::IO
                )),
            );
        }
        for case in context.empty_cases() {
            let pattern: String = format!("Self::{}", case.case_ident());
            by_cases.add_match_case(
                MatchCase::from(format!("({pattern}, {pattern})"))
                    .with_literal(format!("{}::Equal", Self::ORDERING)),
            );
        }
        if context.has_cases() {
            by_cases.add_match_case(
                MatchCase::from("_")
                    .with_literal(cmp_tags("self.tag_number()", "other.tag_number()")),
            );
        }
        let signature: Signature = Signature::from("cmp")
            .with_receiver(Receiver::Borrowed)
            .with_param(Var::from(("other", "&Self")))
            .with_result(Self::ORDERING);
        let cmp: Function = Function::from(signature).with_statement(by_cases);
        ImplBlock::from(self.form_ident(context, Form::Native))
            .with_for_trait("Ord")
            .with_function(cmp)
    }

    /// Generates the equality of the native variant & the ref.
    ///
    /// # Note
    /// - The equality compares the value of the case the native variant holds.
    /// - A struct, list, array or map case is compared as views of the native value & the ref.
    /// - An unrecognized case is compared by its tag number & the bytes of its value.
    fn gen_variant_eq_ref(&self, context: &VariantContext) -> ImplBlock {
        let type_ident: String = self.form_ident(context, Form::Native);
        let ref_ident: String = self.form_ident(context, Form::Ref);
        let mut cases: MatchStatement = MatchStatement::from("self").with_match_case(
            MatchCase::from(self.unrecognized_pattern("unrecognized")).with_literal(
                "other.as_variant().tag() == unrecognized.tag_number && other.as_variant().value() == unrecognized.value.as_slice()",
            ),
        );
        for case in context.fields() {
            let getter: String = self.getter_ident(case);
            let value: String = self.case_borrowed_expression(case, "value");
            let from: Option<(String, String)> = self.view_froms(case.kind());
            let equal: String = match from {
                Some((native, encoded)) => {
                    format!("other.{getter}().map({encoded}) == Some({native}({value}))")
                }
                None => format!("other.{getter}() == Some({value})"),
            };
            cases.add_match_case(
                MatchCase::from(self.case_pattern(case, "value")).with_literal(equal),
            );
        }
        for case in context.empty_cases() {
            cases.add_match_case(
                MatchCase::from(format!("Self::{}", case.case_ident()))
                    .with_literal(format!("other.{}()", case.check_ident())),
            );
        }
        let signature: Signature = Signature::from("eq")
            .with_receiver(Receiver::Borrowed)
            .with_param(Var::from(("other", format!("&super::{ref_ident}<'_>"))))
            .with_result("bool");
        ImplBlock::from(type_ident)
            .with_for_trait(format!("PartialEq<super::{ref_ident}<'_>>").as_str())
            .with_function(Function::from(signature).with_statement(cases))
    }

    /// Generates the impl block with the tag number of the case & a getter for each case.
    fn gen_variant_cases(&self, context: &VariantContext) -> ImplBlock {
        let mut tag_numbers: MatchStatement = MatchStatement::from("self").with_match_case(
            MatchCase::from(self.unrecognized_pattern("unrecognized"))
                .with_literal("unrecognized.tag_number"),
        );
        for case in context.fields() {
            tag_numbers.add_match_case(
                MatchCase::from(self.case_pattern(case, "_"))
                    .with_literal(self.tag_number_expression(case.tag_number())),
            );
        }
        for case in context.empty_cases() {
            tag_numbers.add_match_case(
                MatchCase::from(format!("Self::{}", case.case_ident()))
                    .with_literal(self.tag_number_expression(case.tag_number())),
            );
        }
        let signature: Signature = Signature::from("tag_number")
            .with_receiver(Receiver::Borrowed)
            .with_result(Self::TAG_NUMBER);
        let tag_number: Function = Function::from(signature)
            .with_comment(" Gets the tag number of the case.")
            .with_attribute("must_use")
            .with_access(Access::Public)
            .with_const(true)
            .with_statement(tag_numbers);

        let mut cases: ImplBlock = ImplBlock::from(self.form_ident(context, Form::Native))
            .with_comment(format!(" {}", context.fields_title()))
            .with_function(tag_number);
        for case in context.fields() {
            let signature: Signature = Signature::from(self.getter_ident(case))
                .with_receiver(Receiver::Borrowed)
                .with_result(self.field_getter_type(case, Form::Native, ""));
            let value: MatchStatement = MatchStatement::from("self")
                .with_match_case(
                    MatchCase::from(self.case_pattern(case, "value")).with_literal(format!(
                        "Some({})",
                        self.case_borrowed_expression(case, "value")
                    )),
                )
                .with_match_case(MatchCase::from("_").with_literal("None"));
            cases.add_function(
                self.gen_field_getter(case, Form::Native, signature)
                    .with_statement(value),
            );
        }
        for case in context.empty_cases() {
            let check: Function = self
                .gen_case_check(case)
                .with_const(true)
                .with_literal(format!("matches!(self, Self::{})", case.case_ident()));
            cases.add_function(check);
        }
        cases
    }

    /// Generates the function that gets the encoded length of the tag & the value of the case.
    ///
    /// # Note
    /// - A variant that counts its levels gets its length where it has the levels left for it.
    /// - A variant that nothing holds has every level left.
    fn gen_variant_encoded_len(&self, context: &VariantContext, is_counted: bool) -> Function {
        let encoded_len: Function = self.gen_encoded_len(context.noun());
        if is_counted {
            encoded_len.with_literal(self.len_with_levels())
        } else {
            encoded_len.with_statement(self.variant_len_match(context))
        }
    }

    /// Generates the statement that is the encoded length of the variant, for the case it holds.
    ///
    /// # Note
    /// - The value of a case that is read & written with its levels has the levels left for it.
    /// - The levels left for a value are one less than the variant has.
    /// - The value of a case the variant doesn't know is only its bytes.
    /// - The bytes of an unrecognized case have no levels to count.
    fn variant_len_match(&self, context: &VariantContext) -> MatchStatement {
        let mut len: MatchStatement = MatchStatement::from("self").with_match_case(
            MatchCase::from(self.unrecognized_pattern("unrecognized")).with_literal(format!(
                "{}::variant_bytes_len(unrecognized.value.len())",
                Self::SUPPORT
            )),
        );
        for case in context.fields() {
            let value: String = self.case_element_expression(case, "value");
            len.add_match_case(
                MatchCase::from(self.case_pattern(case, "value")).with_literal(
                    if self.is_nested_field(context, case) {
                        format!(
                            "{}::variant_len_nested({value}, {})",
                            Self::SUPPORT,
                            Self::LEVELS_BELOW
                        )
                    } else {
                        format!("{}::variant_len({value})", Self::SUPPORT)
                    },
                ),
            );
        }
        for case in context.empty_cases() {
            len.add_match_case(
                MatchCase::from(format!("Self::{}", case.case_ident()))
                    .with_literal(self.empty_case_len()),
            );
        }
        len
    }

    /// Generates the function that encodes the tag & the value of the case.
    ///
    /// # Note
    /// - The target isn't checked.
    fn gen_variant_encode_to_slice(&self, context: &VariantContext) -> Function {
        let mut encode: MatchStatement = MatchStatement::from("self").with_match_case(
            MatchCase::from(self.unrecognized_pattern("unrecognized")).with_literal(format!(
                "unsafe {{ {}::encode_variant_bytes_unchecked(unrecognized.tag_number, unrecognized.value.as_slice(), target) }}",
                Self::SUPPORT
            )),
        );
        for case in context.fields() {
            encode.add_match_case(
                MatchCase::from(self.case_pattern(case, "value")).with_literal(format!(
                    "unsafe {{ {}::encode_variant_unchecked({}, {}, target) }}",
                    Self::SUPPORT,
                    self.tag_number_expression(case.tag_number()),
                    self.case_element_expression(case, "value")
                )),
            );
        }
        for case in context.empty_cases() {
            encode.add_match_case(
                MatchCase::from(format!("Self::{}", case.case_ident()))
                    .with_literal(self.empty_case_encode(case)),
            );
        }
        self.gen_encode_to_slice_unchecked(context.noun(), "target")
            .with_statement(encode)
    }

    /// Generates the impl block with the decoding.
    ///
    /// # Note
    /// - A case with a tag number the variant doesn't have is unrecognized.
    /// - An unrecognized case is kept as its tag number & the bytes of its value.
    fn gen_variant_decoding(&self, context: &VariantContext) -> ImplBlock {
        let unrecognized: String = format!(
            "Self::{}({}::UnrecognizedCase {{ tag_number: variant.tag(), value: variant.value().to_vec() }})",
            Self::UNRECOGNIZED,
            Self::UNRECOGNIZED_MOD
        );
        let signature: Signature = Signature::from("decode_unchecked")
            .with_unsafe(true)
            .with_param(Var::from(("bytes", "&[u8]")))
            .with_result("Self");
        let ref_ident: String = self.form_ident(context, Form::Ref);
        let decode_from_slice: Function = self.gen_decode_from_slice(
            context.noun(),
            format!("Ok(super::{ref_ident}::new(bytes)?.decode())"),
        );
        let mut decode_unchecked: Function = Function::from(signature)
            .with_comment(" Decodes the variant from the `bytes`, without validating them.")
            .with_comment("")
            .with_comment(" # Safety")
            .with_comment(" The `bytes` must be a valid encoding.")
            .with_access(Access::Public)
            .with_semi(format!(
                "let variant: {0}::VariantRef<'_> = unsafe {{ {0}::VariantRef::new_unchecked(bytes) }}",
                Self::VARIANT
            ));
        if !context.has_cases() {
            decode_unchecked.add_literal(unrecognized);
        } else {
            let mut cases: MatchStatement = MatchStatement::from("variant.tag().get()");
            for case in context.fields() {
                let decode: &str = self.decode_function(case.is_boxed());
                let value: String =
                    format!("unsafe {{ variant.{decode}::<{}>() }}", case.value_type());
                cases.add_match_case(
                    MatchCase::from(case.tag_number().to_string())
                        .with_literal(format!("Self::{}({value})", case.case_ident())),
                );
            }
            for case in context.empty_cases() {
                cases.add_match_case(
                    MatchCase::from(case.tag_number().to_string())
                        .with_literal(format!("Self::{}", case.case_ident())),
                );
            }
            cases.add_match_case(MatchCase::from("_").with_literal(unrecognized));
            decode_unchecked.add_statement(cases);
        }
        ImplBlock::from(self.form_ident(context, Form::Native))
            .with_comment(" Decoding")
            .with_function(decode_from_slice)
            .with_function(decode_unchecked)
    }
}
