use crate::rust::{
    CaseContext, EmptyCaseContext, FieldKind, Form, RustGenerator, TypeDecContext, TypedField,
    VariantCaseContext, VariantContext,
};
use code_gen::rust::{
    Access, Enum as RustEnum, EnumCase as RustCase, EnumFields, Function, ImplBlock, MatchCase,
    MatchStatement, Receiver, Signature, Var, WithAccess, WithAttributes, WithComments,
    WithFunctions, WithReceiver, WithResult, WithVarParams,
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
        if self.has_writers() {
            block.add_empty_line();
            block.add_statement(self.gen_native_eq_buf(context));
        }
        block.add_empty_line();
        block.add_statement(self.gen_variant_native_cases(context));
        block.add_empty_line();
        let (encoded_len, len_nested): (Function, Option<Function>) =
            self.gen_len_functions(context, context.noun(), |len: &mut Function| {
                len.add_statement(self.variant_len_match(context));
            });
        block.add_statement(self.gen_encoding(
            type_ident.as_str(),
            context.noun(),
            encoded_len,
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
    /// - An unrecognized case is kept and written back unchanged.
    /// - A boxed case holds its value in a `Box`, and a case without a value is a unit case.
    /// - The order isn't derived, since a variant is ordered by its encoded bytes.
    fn gen_variant_dec(&self, context: &VariantContext) -> RustEnum {
        let mut dec: RustEnum = RustEnum::from(self.form_ident(context, Form::Native));
        self.add_schema_docs(&mut dec, context.schema());
        self.add_type_attributes(
            &mut dec,
            context.is_deprecated(),
            &["Clone", "Eq", "PartialEq", "Hash", "Debug"],
        );
        dec.add_case(
            RustCase::from(Self::UNRECOGNIZED)
                .with_comment(" An unrecognized case.")
                .with_fields(EnumFields::Unnamed(vec![
                    format!("{}::UnrecognizedCase", Self::UNRECOGNIZED_MOD).into(),
                ])),
        );
        for case in self.gen_enum_cases(context, |case: &VariantCaseContext| {
            self.stored_value_type(case)
        }) {
            dec.add_case(case);
        }
        dec
    }

    /// Generates the private module with what an unrecognized case holds.
    ///
    /// # Note
    /// - An unrecognized case holds its tag number and the bytes of its value.
    fn gen_variant_unrecognized_mod(&self) -> String {
        let code: String = format!(
            "/// The tag number and the bytes of the value of an unrecognized case.
#[must_use]
#[derive(Clone, Eq, PartialEq, Hash, Debug)]
pub struct UnrecognizedCase {{
pub(super) tag_number: {0},
pub(super) value: Vec<u8>,
}}

impl UnrecognizedCase {{
//! Properties

/// Gets the tag number.
#[must_use]
pub const fn tag_number(&self) -> {0} {{
self.tag_number
}}

/// Gets the bytes of the value.
#[must_use]
pub fn value(&self) -> &[u8] {{
self.value.as_slice()
}}
}}",
            Self::TAG_NUMBER
        );
        let lines: Vec<String> = code.lines().map(str::to_string).collect();
        self.gen_unrecognized_mod(lines.as_slice())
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
    /// - The bytes of a variant are its tag number and then its value.
    /// - Two values of a case are compared by their bytes, and two cases by their tag numbers.
    /// - The type of a value is inferred, since a named type can be too long for rustfmt.
    /// - A case without a value has no bytes to compare.
    fn gen_variant_ord(&self, context: &VariantContext) -> ImplBlock {
        let cmp_tags = |a: &str, b: &str| format!("{}::cmp_tags({a}, {b})", Self::SUPPORT);
        let encodable_unrecognized: MatchCase = MatchCase::from(format!(
            "({}, {})",
            self.unrecognized_pattern("a"),
            self.unrecognized_pattern("b")
        ))
        .with_literal(format!(
            "{}.then_with(|| Ord::cmp(&a.value, &b.value))",
            cmp_tags("a.tag_number", "b.tag_number")
        ));
        let encodable_value = |case: &VariantCaseContext| {
            let (a, b): (String, String) =
                (self.case_pattern(case, "a"), self.case_pattern(case, "b"));
            MatchCase::from(format!("({a}, {b})")).with_literal(format!(
                "{}::Element::cmp_element_bytes({}, {})",
                Self::IO,
                self.case_element_expression(case, "a"),
                self.case_element_expression(case, "b")
            ))
        };
        let empty = |case: &EmptyCaseContext| {
            let pattern: String = format!("Self::{}", case.case_ident());
            MatchCase::from(format!("({pattern}, {pattern})"))
                .with_literal(format!("{}::Equal", Self::ORDERING))
        };
        let mut by_bytes: MatchStatement = self.variant_case_match(
            context,
            "(self, other)",
            Some(encodable_unrecognized),
            encodable_value,
            empty,
        );
        if !context.is_without_cases() {
            by_bytes.add_match_case(
                MatchCase::from("_")
                    .with_literal(cmp_tags("self.tag_number()", "other.tag_number()")),
            );
        }

        let unencodable_unrecognized: MatchCase = MatchCase::from(format!(
            "({}, {})",
            self.unrecognized_pattern("a"),
            self.unrecognized_pattern("b")
        ))
        .with_literal(
            "Ord::cmp(&a.tag_number, &b.tag_number).then_with(|| Ord::cmp(&a.value, &b.value))",
        );
        let unencodable_value = |case: &VariantCaseContext| {
            let (a, b): (String, String) =
                (self.case_pattern(case, "a"), self.case_pattern(case, "b"));
            MatchCase::from(format!("({a}, {b})")).with_literal("Ord::cmp(a, b)")
        };
        let mut by_cases: MatchStatement = self.variant_case_match(
            context,
            "(self, other)",
            Some(unencodable_unrecognized),
            unencodable_value,
            empty,
        );
        if !context.is_without_cases() {
            by_cases.add_match_case(
                MatchCase::from("_")
                    .with_literal("Ord::cmp(&self.tag_number(), &other.tag_number())"),
            );
        }

        let order: MatchStatement = MatchStatement::from(format!(
            "({0}::Source::source_len(self).is_ok(), {0}::Source::source_len(other).is_ok())",
            Self::IO
        ))
        .with_match_case(MatchCase::from("(true, true)").with_statement(by_bytes))
        .with_match_case(
            MatchCase::from("(true, false)").with_literal(format!("{}::Less", Self::ORDERING)),
        )
        .with_match_case(
            MatchCase::from("(false, true)").with_literal(format!("{}::Greater", Self::ORDERING)),
        )
        .with_match_case(MatchCase::from("(false, false)").with_statement(by_cases));

        let signature: Signature = Signature::from("cmp")
            .with_receiver(Receiver::Borrowed)
            .with_param(Var::from(("other", "&Self")))
            .with_result(Self::ORDERING);
        let cmp: Function = Function::from(signature).with_statement(order);
        ImplBlock::from(self.form_ident(context, Form::Native))
            .with_for_trait("Ord")
            .with_function(cmp)
    }

    /// Generates the equality of the native variant and the ref.
    ///
    /// # Note
    /// - The equality compares the value of the case the native variant holds.
    /// - A case with a view is compared as views of the native value and the ref.
    /// - A struct, a list, an array, a set, a map or an optional value has a view.
    /// - An unrecognized case is compared by its tag number and the bytes of its value.
    fn gen_variant_eq_ref(&self, context: &VariantContext) -> ImplBlock {
        let type_ident: String = self.form_ident(context, Form::Native);
        let ref_ident: String = self.form_ident(context, Form::Ref);
        let unrecognized: MatchCase = MatchCase::from(self.unrecognized_pattern("unrecognized")).with_literal(
            "other.as_variant().tag() == unrecognized.tag_number && other.as_variant().value() == unrecognized.value.as_slice()",
        );
        let cases: MatchStatement = self.native_case_match(
            context,
            unrecognized,
            "value",
            |case: &VariantCaseContext| self.case_eq_ref(case),
            |case: &EmptyCaseContext| format!("other.{}()", case.check_ident()),
        );
        let signature: Signature = Signature::from("eq")
            .with_receiver(Receiver::Borrowed)
            .with_param(Var::from(("other", format!("&super::{ref_ident}<'_>"))))
            .with_result("bool");
        ImplBlock::from(type_ident)
            .with_for_trait(format!("PartialEq<super::{ref_ident}<'_>>").as_str())
            .with_function(Function::from(signature).with_statement(cases))
    }

    /// Gets the expression that checks if the `value` of the `case` equals the `other` ref.
    ///
    /// # Note
    /// - A value with a view is compared as views of the native value and the ref.
    /// - An optional value or a bitset is compared by its `Element` impl.
    fn case_eq_ref(&self, case: &VariantCaseContext) -> String {
        let getter: String = self.getter_ident(case);
        let value: String = self.case_borrowed_expression(case, "value");
        if let FieldKind::Element { .. } = case.kind() {
            let (value, element): (String, String) =
                (format!("Some({value})"), format!("other.{getter}()"));
            return self.element_eq(true, value.as_str(), element.as_str());
        }
        match self.view_froms(case.kind()) {
            Some((native, encoded)) => {
                format!("other.{getter}().map({encoded}) == Some({native}({value}))")
            }
            None => format!("other.{getter}() == Some({value})"),
        }
    }

    /// Generates the impl block with the tag number of the case and a getter for each case.
    ///
    /// # Note
    /// - A case without a value has a check instead of a getter.
    fn gen_variant_native_cases(&self, context: &VariantContext) -> ImplBlock {
        let mut cases: ImplBlock = ImplBlock::from(self.form_ident(context, Form::Native))
            .with_comment(format!(" {}", context.fields_title()))
            .with_function(self.gen_variant_tag_number(context));
        for case in context.declared_cases() {
            cases.add_function(match case {
                CaseContext::Value(case) => self.gen_native_case_getter(case),
                CaseContext::Empty(case) => self
                    .gen_case_check(case)
                    .with_const(true)
                    .with_literal(format!("matches!(self, Self::{})", case.case_ident())),
            });
        }
        cases
    }

    /// Generates the function that gets the tag number of the case.
    fn gen_variant_tag_number(&self, context: &VariantContext) -> Function {
        let unrecognized: MatchCase = MatchCase::from(self.unrecognized_pattern("unrecognized"))
            .with_literal("unrecognized.tag_number");
        let tag_numbers: MatchStatement = self.native_case_match(
            context,
            unrecognized,
            "_",
            |case: &VariantCaseContext| self.tag_number_expression(case.tag_number()),
            |case: &EmptyCaseContext| self.tag_number_expression(case.tag_number()),
        );
        let signature: Signature = Signature::from("tag_number")
            .with_receiver(Receiver::Borrowed)
            .with_result(Self::TAG_NUMBER);
        Function::from(signature)
            .with_comment(" Gets the tag number of the case.")
            .with_attribute("must_use")
            .with_access(Access::Public)
            .with_const(true)
            .with_statement(tag_numbers)
    }

    /// Generates the getter of the `case`, which gives its value when the variant holds it.
    fn gen_native_case_getter(&self, case: &VariantCaseContext) -> Function {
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
        self.gen_field_getter(case, Form::Native, signature)
            .with_statement(value)
    }

    /// Generates the statement that is the encoded length of the variant, for the case it holds.
    ///
    /// # Note
    /// - The value of a case that is read and written with its levels has the levels left for it.
    /// - The levels left for a value are one less than the variant has.
    /// - The value of a case the variant doesn't know is only its bytes.
    /// - The bytes of an unrecognized case have no levels to count.
    fn variant_len_match(&self, context: &VariantContext) -> MatchStatement {
        let unrecognized: MatchCase = MatchCase::from(self.unrecognized_pattern("unrecognized"))
            .with_literal(format!(
                "{}::variant_bytes_len(unrecognized.value.len())",
                Self::SUPPORT
            ));
        let value = |case: &VariantCaseContext| {
            let value: String = self.case_element_expression(case, "value");
            if self.is_nested_field(context, case) {
                format!(
                    "{}::variant_len_nested({value}, {})",
                    Self::SUPPORT,
                    Self::LEVELS_BELOW
                )
            } else {
                format!("{}::variant_len({value})", Self::SUPPORT)
            }
        };
        self.native_case_match(
            context,
            unrecognized,
            "value",
            value,
            |_: &EmptyCaseContext| self.empty_case_len(),
        )
    }

    /// Generates the function that encodes the tag and the value of the case.
    ///
    /// # Note
    /// - The target isn't checked.
    fn gen_variant_encode_to_slice(&self, context: &VariantContext) -> Function {
        let unrecognized: MatchCase = MatchCase::from(self.unrecognized_pattern("unrecognized"))
            .with_literal(format!(
                "unsafe {{ {}::encode_variant_bytes_unchecked(unrecognized.tag_number, unrecognized.value.as_slice(), target) }}",
                Self::SUPPORT
            ));
        let value = |case: &VariantCaseContext| {
            format!(
                "unsafe {{ {}::encode_variant_unchecked({}, {}, target) }}",
                Self::SUPPORT,
                self.tag_number_expression(case.tag_number()),
                self.case_element_expression(case, "value")
            )
        };
        let encode: MatchStatement = self.native_case_match(
            context,
            unrecognized,
            "value",
            value,
            |case: &EmptyCaseContext| self.empty_case_encode(case),
        );
        self.gen_encode_to_slice_unchecked(context.noun(), "target")
            .with_statement(encode)
    }

    /// Generates the impl block with the decoding.
    ///
    /// # Note
    /// - A case with a tag number the variant doesn't have is unrecognized.
    /// - An unrecognized case is kept as its tag number and the bytes of its value.
    fn gen_variant_decoding(&self, context: &VariantContext) -> ImplBlock {
        let mut decode_unchecked: Function = self
            .gen_decode_unchecked(context.noun())
            .with_semi(format!(
                "let variant: {0}::VariantRef<'_> = unsafe {{ {0}::VariantRef::new_unchecked(bytes) }}",
                Self::VARIANT
            ));
        self.add_variant_decode_match(context, &mut decode_unchecked);
        self.gen_native_decoding(context, decode_unchecked)
    }

    /// Adds the statement that decodes the case of the `variant` ref to the `decode` function.
    fn add_variant_decode_match(&self, context: &VariantContext, decode: &mut Function) {
        let unrecognized: String = format!(
            "Self::{}({}::UnrecognizedCase {{ tag_number: variant.tag(), value: variant.value().to_vec() }})",
            Self::UNRECOGNIZED,
            Self::UNRECOGNIZED_MOD
        );
        let value = |case: &VariantCaseContext| {
            let decode: &str = self.decode_function(case.is_boxed());
            format!(
                "Self::{}(unsafe {{ variant.{decode}::<{}>() }})",
                case.case_ident(),
                case.value_type()
            )
        };
        let empty = |case: &EmptyCaseContext| format!("Self::{}", case.case_ident());
        self.add_variant_tag_match(context, decode, value, empty, unrecognized);
    }
}
