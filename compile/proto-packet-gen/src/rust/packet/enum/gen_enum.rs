use crate::SchemaWriter;
use crate::rust::{Form, RustGenerator};
use code_gen::rust::{
    Access, Enum as RustEnum, EnumCase as RustCase, EnumFields, Function, ImplBlock, MatchCase,
    MatchStatement, Receiver, Signature, Var, WithAccess, WithAttributes, WithComments,
    WithDerives, WithFunctions, WithReceiver, WithResult, WithUnsafeFlag, WithVarParams,
};
use code_gen::{Block, WithStatements};
use proto_packet_tree::{Enum, EnumCase, WithCaseName, WithTypeName};

impl RustGenerator {
    //! Enums

    /// Generates the code of the `enumeration`, which has only its native form.
    ///
    /// # Note
    /// - An enum has a case for the tag numbers it has no case for.
    /// - That case keeps a tag number the enum doesn't know & writes it back unchanged.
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
        if self.is_serde() {
            self.add_enum_serde(enumeration, &mut block);
        }
        vec![(Form::Native, block)]
    }

    /// Gets the Rust identifier of the `enumeration`.
    pub(crate) fn enum_ident(&self, enumeration: &Enum) -> String {
        self.ident(self.rust_name(enumeration, enumeration.type_name().value()))
    }

    /// Gets the Rust identifier of the `case`.
    pub(crate) fn case_ident(&self, case: &EnumCase) -> String {
        self.ident(self.rust_name(case, case.case_name().value()))
    }

    /// Generates the start of the file of the `enumeration`, which allows the lint its names break.
    fn gen_enum_lints(&self, enumeration: &Enum) -> Block {
        let is_camel_case: bool = self
            .is_camel_case(self.rust_name(enumeration, enumeration.type_name().value()))
            && enumeration.cases().iter().all(|case: &EnumCase| {
                self.is_camel_case(self.rust_name(case, case.case_name().value()))
            });
        let mut block: Block = Block::default();
        if !is_camel_case {
            block.add_literal("#![allow(non_camel_case_types)]");
            block.add_empty_line();
        }
        block
    }

    /// Generates the declaration.
    ///
    /// # Note
    /// - The order isn't derived, since an enum is ordered by its tag numbers.
    fn gen_enum_dec(&self, enumeration: &Enum) -> RustEnum {
        let mut dec: RustEnum = RustEnum::from(self.enum_ident(enumeration));
        self.add_schema_docs(&mut dec, SchemaWriter.enum_text(enumeration).as_str());
        dec.add_attribute("must_use");
        for derive in ["Copy", "Clone", "Eq", "PartialEq", "Hash", "Debug"] {
            dec.add_derive(derive);
        }
        dec.set_access(Access::Public);
        dec.add_case(
            RustCase::from(Self::UNRECOGNIZED)
                .with_comment(" An unrecognized case.")
                .with_fields(EnumFields::Unnamed(vec![
                    format!("{}::UnrecognizedTagNumber", Self::UNRECOGNIZED_MOD).into(),
                ])),
        );
        for case in enumeration.cases() {
            dec.add_case(
                RustCase::from(self.case_ident(case))
                    .with_comment(format!(" The `{}` case.", case.case_name())),
            );
        }
        dec
    }

    /// Generates the private module with the tag number an unrecognized case holds.
    fn gen_enum_unrecognized_mod(&self) -> String {
        let lines: [String; 6] = [
            "/// The tag number of an unrecognized case.".to_string(),
            "#[must_use]".to_string(),
            "#[derive(Copy, Clone, Eq, PartialEq, Hash, Debug)]".to_string(),
            "pub struct UnrecognizedTagNumber {".to_string(),
            format!("pub(super) tag_number: {},", Self::TAG_NUMBER),
            "}".to_string(),
        ];
        self.gen_unrecognized_mod(lines.as_slice())
    }

    /// Gets the expression of the unrecognized case with the `tag_number`.
    fn unrecognized_expression(&self) -> String {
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
            .with_function(self.gen_from_tag_number_optional())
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
            return from_tag_number.with_literal(self.unrecognized_expression());
        }
        let mut cases: MatchStatement = MatchStatement::from("tag_number.get()");
        for case in enumeration.cases() {
            cases.add_match_case(
                MatchCase::from(case.tag_number().to_string())
                    .with_literal(format!("Self::{}", self.case_ident(case))),
            );
        }
        cases.add_match_case(MatchCase::from("_").with_literal(self.unrecognized_expression()));
        from_tag_number.with_statement(cases)
    }

    /// Generates the function that gets the case with a tag number of a `u32`.
    ///
    /// # Note
    /// - The function is `const`, so it has no `map`.
    fn gen_from_tag_number_optional(&self) -> Function {
        let signature: Signature = Signature::from("from_tag_number_optional")
            .with_param(Var::from(("tag_number", "u32")))
            .with_result("Option<Self>");
        Function::from(signature)
            .with_comment(" Gets the case with the `tag_number`.")
            .with_comment("")
            .with_comment(" Returns `None` when the `tag_number` is invalid.")
            .with_attribute("must_use")
            .with_access(Access::Public)
            .with_const(true)
            .with_literal("if tag_number > u16::MAX as u32 { return None; }")
            .with_statement(
                MatchStatement::from(format!("{}::new(tag_number as u16)", Self::TAG_NUMBER))
                    .with_match_case(
                        MatchCase::from("Some(tag_number)")
                            .with_literal("Some(Self::from_tag_number(tag_number))"),
                    )
                    .with_match_case(MatchCase::from("None").with_literal("None")),
            )
    }
}

impl RustGenerator {
    //! Enum Properties

    /// Generates the `Ord` impl, which compares the tag numbers of two cases.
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
        let signature: Signature = Signature::from("tag_number")
            .with_receiver(Receiver::Owned)
            .with_result(Self::TAG_NUMBER);
        let tag_number: Function = Function::from(signature)
            .with_comment(" Gets the tag number.")
            .with_attribute("must_use")
            .with_access(Access::Public)
            .with_const(true)
            .with_statement(tag_numbers);
        ImplBlock::from(self.enum_ident(enumeration))
            .with_comment(" Properties")
            .with_function(tag_number)
    }

    /// Generates the impl of the `Enum` trait of the runtime.
    ///
    /// # Note
    /// - The trait reads & writes the enum, & makes it an element of a list.
    /// - The functions call the functions of the enum itself, which come first by their path.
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
