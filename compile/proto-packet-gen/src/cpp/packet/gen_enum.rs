use crate::cpp::{CppGenerator, FunctionDef, ProjectContext, Specialization};
use code_gen::cpp::{Enum, EnumCase, SwitchCase, SwitchStatement, WithComments};
use code_gen::{Block, WithStatements};
use proto_packet_tree::{QualifiedNameRef, TypeDec, WithCaseName, WithDeprecated};

impl CppGenerator {
    //! Enums

    /// Gets the C++ enum of the `enumeration` with the linked `name`.
    ///
    /// # Note
    /// - A value is its tag number, so a value of a tag number the enum doesn't know is kept.
    /// - A deprecated case has the attribute after its name, where C++ puts it.
    pub(crate) fn gen_enum(
        &self,
        type_dec: &TypeDec,
        enumeration: &proto_packet_tree::Enum,
    ) -> Enum {
        let name: String = self.deprecated_name(Self::LANGUAGE.type_name(type_dec), type_dec);
        let mut result: Enum = Enum::from(name).with_underlying_type("std::uint16_t");
        for comment in self.type_docs(type_dec) {
            result.add_comment(comment);
        }
        for case in enumeration.cases() {
            let attribute: &str = if case.is_deprecated() {
                " [[deprecated]]"
            } else {
                ""
            };
            let mut cpp_case: EnumCase =
                EnumCase::from(format!("{}{attribute}", self.case_ident(case)))
                    .with_value(case.tag_number().to_string());
            for comment in self.member_docs(case) {
                cpp_case.add_comment(comment);
            }
            result.add_case(cpp_case);
        }
        result
    }

    /// Gets the names of the cases of the `enumeration` with the linked `name`.
    ///
    /// # Note
    /// - The names are the names in the schema, which are the names in JSON.
    pub(crate) fn gen_enum_cases(
        &self,
        cx: &ProjectContext,
        name: QualifiedNameRef<'_>,
        enumeration: &proto_packet_tree::Enum,
    ) -> Specialization {
        let cpp_type: String = self.qualified_name(cx, name);
        let mut to_name: Block = Block::default();
        let mut from_name: Block = Block::default();
        if !enumeration.cases().is_empty() {
            let mut switch: SwitchStatement = SwitchStatement::from("value");
            for case in enumeration.cases() {
                let ident: String = self.case_ident(case);
                let case_name: &str = case.case_name().value();
                switch.add_switch_case(
                    SwitchCase::from(format!("Value::{ident}"))
                        .with_semi(format!("return \"{case_name}\""))
                        .with_break(false),
                );
                from_name.add_literal(format!("if (name == \"{case_name}\") {{"));
                from_name.add_semi(format!("    value = Value::{ident}"));
                from_name.add_semi("    return true");
                from_name.add_literal("}");
            }
            to_name.add_statement(switch);
        }
        to_name.add_semi("return {}");
        from_name.add_semi("return false");
        let body: Block = Block::default()
            .with_semi(format!("using Value = {cpp_type}"))
            .with_empty_line()
            .with_statement(
                FunctionDef::new("static std::string_view name")
                    .with_param("Value", "value")
                    .with_tail(" noexcept")
                    .with_body(to_name),
            )
            .with_empty_line()
            .with_statement(
                FunctionDef::new("static bool from_name")
                    .with_param("std::string_view", "name")
                    .with_param("Value&", "value")
                    .with_tail(" noexcept")
                    .with_body(from_name),
            );
        Specialization::new(format!("EnumCases<{cpp_type}>"))
            .with_comment(format!(
                " The names of the cases of `{}`.",
                cx.type_cpp_name(name)
            ))
            .with_body(body)
    }
}
