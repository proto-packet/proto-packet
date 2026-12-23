use crate::SchemaWriter;
use crate::rust::{Form, RustGenerator};
use code_gen::rust::{
    Access, Enum as RustEnum, EnumCase as RustCase, EnumFields, Function, ImplBlock, MatchCase,
    MatchStatement, Receiver, Signature, Var, WithAccess, WithAttributes, WithComments,
    WithFunctions, WithReceiver, WithResult, WithUnsafeFlag, WithVarParams,
};
use code_gen::{Block, WithStatements};
use proto_packet_tree::{Enum, EnumCase, WithCaseName, WithDeprecated};

impl RustGenerator {
    //! Enums

    /// Generates the code of the native form of the `enumeration`, its only form.
    ///
    /// # Note
    /// - An enum has a case for the tag numbers it has no case for.
    /// - That case keeps a tag number the enum doesn't know and writes it back unchanged.
    /// - The tag number of that case is in a private module, so only `from_tag_number` makes it.
    pub(crate) fn gen_enum(&self, enumeration: &Enum) -> Vec<(Form, Block)> {
        let mut block: Block = self.gen_enum_lints(enumeration);
        block.add_statement(self.gen_enum_dec(enumeration));
        block.add_empty_line();
        block.add_literal(self.gen_enum_unrecognized_mod());
        block.add_empty_line();
        block.add_statement(self.gen_enum_construction(enumeration));
        block.add_empty_line();
        block.add_statement(self.gen_enum_ord(enumeration));
        block.add_empty_line();
        block.add_statement(self.gen_partial_ord(self.enum_ident(enumeration)));
        block.add_empty_line();
        block.add_statement(self.gen_enum_properties(enumeration));
        block.add_empty_line();
        block.add_statement(self.gen_enum_trait(enumeration));
        block.add_empty_line();
        block.add_literal(format!(
            "proto_packet::impl_enum_element!({});",
            self.enum_ident(enumeration)
        ));
        if self.is_serde() {
            self.add_enum_serde(enumeration, &mut block);
        }
        vec![(Form::Native, block)]
    }

    /// Gets the Rust identifier of the `enumeration`.
    pub(crate) fn enum_ident(&self, enumeration: &Enum) -> String {
        self.ident(Self::LANGUAGE.type_name(enumeration))
    }

    /// Gets the Rust identifier of the `case`.
    pub(crate) fn case_ident(&self, case: &EnumCase) -> String {
        self.ident(Self::LANGUAGE.case_name(case))
    }

    /// Generates the start of the file of the `enumeration`.
    ///
    /// # Note
    /// - The cases are linted as camel case, since they are cases of a Rust enum.
    fn gen_enum_lints(&self, enumeration: &Enum) -> Block {
        let mut names: Vec<&str> = vec![Self::LANGUAGE.type_name(enumeration)];
        names.extend(
            enumeration
                .cases()
                .iter()
                .map(|case: &EnumCase| Self::LANGUAGE.case_name(case)),
        );
        self.gen_lints(&names, &[])
    }

    /// Generates the declaration.
    ///
    /// # Note
    /// - The order isn't derived, since an enum is ordered by its tag numbers.
    fn gen_enum_dec(&self, enumeration: &Enum) -> RustEnum {
        let mut dec: RustEnum = RustEnum::from(self.enum_ident(enumeration));
        self.add_schema_docs(&mut dec, SchemaWriter.enum_text(enumeration).as_str());
        self.add_type_attributes(
            &mut dec,
            enumeration.is_deprecated(),
            &["Copy", "Clone", "Eq", "PartialEq", "Hash", "Debug"],
        );
        self.add_enum_cases(enumeration, &mut dec);
        dec
    }

    /// Adds the unrecognized case and a case for each case of the `enumeration` to the `dec`.
    fn add_enum_cases(&self, enumeration: &Enum, dec: &mut RustEnum) {
        dec.add_case(
            RustCase::from(Self::UNRECOGNIZED)
                .with_comment(" An unrecognized case.")
                .with_fields(EnumFields::Unnamed(vec![
                    format!("{}::UnrecognizedTagNumber", Self::UNRECOGNIZED_MOD).into(),
                ])),
        );
        for case in enumeration.cases() {
            let rust_case: RustCase = RustCase::from(self.case_ident(case))
                .with_comment(format!(" The `{}` case.", case.case_name()));
            dec.add_case(self.with_deprecated(rust_case, case.is_deprecated()));
        }
    }

    /// Generates the private module with the tag number an unrecognized case holds.
    fn gen_enum_unrecognized_mod(&self) -> String {
        let lines: Vec<String> = vec![
            "/// The tag number of an unrecognized case.".to_string(),
            "#[must_use]".to_string(),
            "#[derive(Copy, Clone, Eq, PartialEq, Hash, Debug)]".to_string(),
            "pub struct UnrecognizedTagNumber {".to_string(),
            format!("pub(super) tag_number: {},", Self::TAG_NUMBER),
            "}".to_string(),
        ];
        self.gen_unrecognized_mod(lines.as_slice())
    }

    /// Gets the expression of the unrecognized case, from a local `tag_number`.
    fn enum_unrecognized_expression(&self) -> String {
        format!(
            "Self::{}({}::UnrecognizedTagNumber {{ tag_number }})",
            Self::UNRECOGNIZED,
            Self::UNRECOGNIZED_MOD
        )
    }
}

impl RustGenerator {
    //! Enum Construction

    /// Generates the impl block that gets a case from a tag number.
    fn gen_enum_construction(&self, enumeration: &Enum) -> ImplBlock {
        ImplBlock::from(self.enum_ident(enumeration))
            .with_comment(" Construction")
            .with_function(self.gen_from_tag_number(enumeration))
    }

    /// Generates the function that gets the case with a tag number.
    ///
    /// # Note
    /// - Every tag number is a case, so `from_tag_number` never fails.
    fn gen_from_tag_number(&self, enumeration: &Enum) -> Function {
        let signature: Signature = Signature::from("from_tag_number")
            .with_param(Var::from(("tag_number", Self::TAG_NUMBER)))
            .with_result("Self");
        let from_tag_number: Function = Function::from(signature)
            .with_comment(" Gets the case with the `tag_number`.")
            .with_access(Access::Public)
            .with_const(true);
        if enumeration.cases().is_empty() {
            return from_tag_number.with_literal(self.enum_unrecognized_expression());
        }
        from_tag_number.with_statement(self.enum_case_from_tag_numbers(enumeration))
    }

    /// Generates the match that gets the case of a `tag_number`.
    fn enum_case_from_tag_numbers(&self, enumeration: &Enum) -> MatchStatement {
        let mut cases: MatchStatement = MatchStatement::from("tag_number.get()");
        for case in enumeration.cases() {
            cases.add_match_case(
                MatchCase::from(case.tag_number().to_string())
                    .with_literal(format!("Self::{}", self.case_ident(case))),
            );
        }
        cases
            .with_match_case(MatchCase::from("_").with_literal(self.enum_unrecognized_expression()))
    }
}

impl RustGenerator {
    //! Enum Properties

    /// Generates the `Ord` impl, by the tag numbers of the cases.
    fn gen_enum_ord(&self, enumeration: &Enum) -> ImplBlock {
        let signature: Signature = Signature::from("cmp")
            .with_receiver(Receiver::Borrowed)
            .with_param(Var::from(("other", "&Self")))
            .with_result(Self::ORDERING);
        let cmp: Function = Function::from(signature)
            .with_literal("Ord::cmp(&self.tag_number(), &other.tag_number())");
        ImplBlock::from(self.enum_ident(enumeration))
            .with_for_trait("Ord")
            .with_function(cmp)
    }

    /// Generates the impl block with the tag number of each case.
    fn gen_enum_properties(&self, enumeration: &Enum) -> ImplBlock {
        let signature: Signature = Signature::from("tag_number")
            .with_receiver(Receiver::Owned)
            .with_result(Self::TAG_NUMBER);
        let tag_number: Function = Function::from(signature)
            .with_comment(" Gets the tag number.")
            .with_attribute("must_use")
            .with_access(Access::Public)
            .with_const(true)
            .with_statement(self.enum_tag_numbers(enumeration));
        ImplBlock::from(self.enum_ident(enumeration))
            .with_comment(" Properties")
            .with_function(tag_number)
    }

    /// Generates the match that gets the tag number of the case.
    fn enum_tag_numbers(&self, enumeration: &Enum) -> MatchStatement {
        let mut tag_numbers: MatchStatement = MatchStatement::from("self").with_match_case(
            MatchCase::from(format!("Self::{}(unrecognized)", Self::UNRECOGNIZED))
                .with_literal("unrecognized.tag_number"),
        );
        for case in enumeration.cases() {
            tag_numbers.add_match_case(
                MatchCase::from(format!("Self::{}", self.case_ident(case)))
                    .with_literal(self.tag_number_expression(case.tag_number().get())),
            );
        }
        tag_numbers
    }

    /// Generates the impl of the `Enum` trait of the runtime.
    ///
    /// # Note
    /// - The trait gives the tag number the enum is read and written as.
    /// - The `impl_enum_element` macro of the runtime then makes the enum a source and an element.
    /// - The functions call those of the enum by their path, so they are found first.
    fn gen_enum_trait(&self, enumeration: &Enum) -> ImplBlock {
        let from_tag_number: Function = Function::from(
            Signature::from("from_tag_number")
                .with_param(Var::from(("tag_number", Self::TAG_NUMBER)))
                .with_result("Self"),
        )
        .with_literal("Self::from_tag_number(tag_number)");
        let tag_number: Function = Function::from(
            Signature::from("tag_number")
                .with_receiver(Receiver::Owned)
                .with_result(Self::TAG_NUMBER),
        )
        .with_literal("Self::tag_number(self)");
        ImplBlock::from(self.enum_ident(enumeration))
            .with_unsafe(true)
            .with_for_trait(format!("{}::Enum", Self::TYPES).as_str())
            .with_function(from_tag_number)
            .with_function(tag_number)
    }
}
