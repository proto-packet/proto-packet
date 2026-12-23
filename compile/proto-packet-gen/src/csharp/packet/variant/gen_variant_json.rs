use crate::csharp::packet::variant::VariantCaseContext;
use crate::csharp::{CSharpContext, CSharpGenerator};
use code_gen::csharp::{Function, IfStatement, SwitchCase, SwitchStatement};
use code_gen::{Block, WithStatements};

impl CSharpGenerator {
    //! Variant JSON

    /// Generates the `WriteJson` function of the codec of a variant with the `cases`.
    ///
    /// # Note
    /// - A case is an object with its name and its value, and a case without a value is its name.
    /// - A case the type doesn't know is an object with its tag number and its encoded value.
    pub(super) fn gen_variant_write_json(
        &self,
        context: &CSharpContext,
        cases: &[VariantCaseContext],
        type_path: &str,
    ) -> Function {
        let mut switch: SwitchStatement = SwitchStatement::from("value");
        for case in cases {
            let class: String = format!("{type_path}.{}", case.ident());
            let switch_case: SwitchCase = match case.value_tag() {
                Some(value_tag) => SwitchCase::from(format!("{class} item"))
                    .with_semi(format!(
                        "{}.StartJson(writer, \"{}\"u8)",
                        Self::VARIANTS,
                        case.name()
                    ))
                    .with_semi(format!(
                        "{}.WriteJson(writer, item.Value, levels)",
                        context.codec_of(value_tag)
                    ))
                    .with_semi("writer.EndObject()"),
                None => SwitchCase::from(class)
                    .with_semi(format!("writer.PlainString(\"{}\"u8)", case.name())),
            };
            switch.add_switch_case(switch_case);
        }
        switch.add_switch_case(
            SwitchCase::from(format!("{type_path}.Unrecognized item")).with_semi(format!(
                "{}.WriteJson(writer, item.TagNumber, item.Value)",
                Self::VARIANTS
            )),
        );
        switch.add_switch_case(self.default_throw());
        self.codec_write_json(type_path)
            .with_semi(Self::BELOW)
            .with_statement(switch)
    }

    /// Generates the `ReadJson` function of the codec of a variant with the `cases`.
    ///
    /// # Note
    /// - A case without a value is read from its name, or from an object with its name and `null`.
    /// - A property named by the text of a tag number is the base-64 text of the encoded case.
    pub(super) fn gen_variant_read_json(
        &self,
        context: &CSharpContext,
        cases: &[VariantCaseContext],
        type_path: &str,
    ) -> Function {
        let json_read: &str = Self::JSON_READ;
        let no_case: Block = Block::default().with_semi(format!("throw {json_read}.NoCase()"));
        self.codec_read_json(type_path)
            .with_semi(Self::BELOW)
            .with_statement(self.json_case_name_read(cases, type_path))
            .with_semi(format!("{json_read}.StartObject(ref reader)"))
            .with_statement(
                IfStatement::from(format!("!{json_read}.NextProperty(ref reader)"))
                    .with_success_statements(no_case),
            )
            .with_semi(format!("{type_path} result"))
            .with_statement(self.json_case_read(context, cases, type_path))
            .with_semi(format!("{json_read}.EndCase(ref reader)"))
            .with_semi("return result")
    }

    /// Gets the statement that reads a case without a value from its name.
    fn json_case_name_read(&self, cases: &[VariantCaseContext], type_path: &str) -> IfStatement {
        let mut block: Block = Block::default();
        for case in cases.iter().filter(|case| case.value_tag().is_none()) {
            let condition: String = format!("reader.ValueTextEquals(\"{}\"u8)", case.name());
            let new: String = format!("return new {type_path}.{}()", case.ident());
            block.add_statement(
                IfStatement::from(condition)
                    .with_success_statements(Block::default().with_semi(new)),
            );
        }
        block.add_semi(format!(
            "throw {}.UnknownCase({}.Utf8(ref reader))",
            Self::JSON_READ,
            Self::JSON_READ
        ));
        IfStatement::from("reader.TokenType == global::System.Text.Json.JsonTokenType.String")
            .with_success_statements(block)
    }

    /// Gets the statements that read the property of the case of a variant into `result`.
    fn json_case_read(
        &self,
        context: &CSharpContext,
        cases: &[VariantCaseContext],
        type_path: &str,
    ) -> Block {
        let mut branches: Vec<(String, Block)> = cases
            .iter()
            .map(|case: &VariantCaseContext| {
                let condition: String = format!("reader.ValueTextEquals(\"{}\"u8)", case.name());
                (
                    condition,
                    self.json_named_case_read(context, case, type_path),
                )
            })
            .collect();
        let by_tag: Block = self.json_tag_case_read(context, cases, type_path);
        if branches.is_empty() {
            return by_tag;
        }
        let (condition, block): (String, Block) = branches.remove(0);
        let mut statement: IfStatement =
            IfStatement::from(condition).with_success_statements(block);
        for (condition, block) in branches {
            statement.add_else_if(condition, block);
        }
        statement.set_else_statements(by_tag);
        Block::default().with_statement(statement)
    }

    /// Gets the statements that read the value of the `case` from the property with its name.
    fn json_named_case_read(
        &self,
        context: &CSharpContext,
        case: &VariantCaseContext,
        type_path: &str,
    ) -> Block {
        let json_read: &str = Self::JSON_READ;
        let class: String = format!("{type_path}.{}", case.ident());
        let block: Block = Block::default().with_semi(format!("{json_read}.Value(ref reader)"));
        match case.value_tag() {
            Some(value_tag) => block.with_semi(format!(
                "result = new {class}({}.ReadJson(ref reader, levels))",
                context.codec_of(value_tag)
            )),
            None => block
                .with_semi(format!("{json_read}.Null(ref reader)"))
                .with_semi(format!("result = new {class}()")),
        }
    }

    /// Gets the statements that read a case from the property with its tag number.
    fn json_tag_case_read(
        &self,
        context: &CSharpContext,
        cases: &[VariantCaseContext],
        type_path: &str,
    ) -> Block {
        let json_read: &str = Self::JSON_READ;
        let mut switch: SwitchStatement = SwitchStatement::from("tag");
        for case in cases {
            let class: String = format!("{type_path}.{}", case.ident());
            let switch_case: SwitchCase = SwitchCase::from(case.tag_number().to_string());
            let switch_case: SwitchCase = match case.value_tag() {
                Some(value_tag) => switch_case.with_semi(format!(
                    "result = new {class}({json_read}.Encoded<{}, {}>(ref reader, levels))",
                    context.type_of(value_tag),
                    context.codec_of(value_tag)
                )),
                None => switch_case
                    .with_semi(format!("{json_read}.EncodedEmpty(ref reader)"))
                    .with_semi(format!("result = new {class}()")),
            };
            switch.add_switch_case(switch_case);
        }
        switch.add_switch_case(SwitchCase::default().with_semi(format!(
            "result = new {type_path}.Unrecognized(tag, {json_read}.Bytes(ref reader))"
        )));
        let unknown: Block = Block::default().with_semi(format!(
            "throw {json_read}.UnknownCase({json_read}.Utf8(ref reader))"
        ));
        Block::default()
            .with_semi(format!("ushort tag = {json_read}.Tag(ref reader)"))
            .with_statement(IfStatement::from("tag == 0").with_success_statements(unknown))
            .with_semi(format!("{json_read}.Value(ref reader)"))
            .with_statement(switch)
    }
}
