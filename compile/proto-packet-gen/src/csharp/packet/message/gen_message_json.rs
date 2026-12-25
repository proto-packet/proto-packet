use crate::csharp::{CSharpContext, CSharpField, CSharpGenerator};
use code_gen::csharp::{Function, SwitchCase, SwitchStatement};
use code_gen::{Block, WithStatements};

impl CSharpGenerator {
    //! Message JSON

    /// Generates the `ReadJson` function of the codec of a message with the `fields`.
    ///
    /// # Note
    /// - A property named by the text of a tag number is the base-64 text of the encoded field.
    /// - A property named by an unknown tag number is an unknown field.
    /// - Any other property is skipped.
    pub(super) fn gen_message_read_json(
        &self,
        context: &CSharpContext,
        fields: &[CSharpField],
        type_path: &str,
    ) -> Function {
        let mut function: Function = self.codec_read_json(type_path).with_semi(Self::BELOW);
        let locals: [&str; 1] = [
            "global::System.Collections.Generic.List<global::System.Collections.Generic.KeyValuePair<ushort, byte[]>>? unknownFields = null",
        ];
        let other: Block = self.json_tag_read(context, fields);
        self.add_json_fields_read(&mut function, context, fields, &locals, other);
        let values: Vec<String> = fields
            .iter()
            .enumerate()
            .map(|(index, field): (usize, &CSharpField)| self.json_field_value(field, index))
            .collect();
        let finish: String = format!(
            "_unknownFields = {}.FinishUnknownFields(unknownFields)",
            Self::JSON_READ
        );
        let extra: Option<&str> = Some(finish.as_str());
        self.add_new_value(&mut function, type_path, fields, values, extra);
        function
    }

    /// Gets the statements that read a property of a message with the `fields` by its tag number.
    fn json_tag_read(&self, context: &CSharpContext, fields: &[CSharpField]) -> Block {
        let json_read: &str = Self::JSON_READ;
        let mut switch: SwitchStatement = SwitchStatement::from("tag")
            .with_switch_case(SwitchCase::from("0").with_semi("reader.Skip()"));
        for (index, field) in fields.iter().enumerate() {
            let codec: String = context.codec_of(field.value_tag());
            let read: String = format!(
                "field{index}.ReadEncoded<{codec}>(ref reader, levels, \"{}\")",
                field.name()
            );
            switch
                .add_switch_case(SwitchCase::from(field.tag_number().to_string()).with_semi(read));
        }
        let unknown: String =
            format!("{json_read}.UnknownField(ref reader, tag, ref unknownFields)");
        switch.add_switch_case(SwitchCase::default().with_semi(unknown));
        Block::default()
            .with_semi(format!("ushort tag = {json_read}.Tag(ref reader)"))
            .with_semi(format!("{json_read}.Value(ref reader)"))
            .with_statement(switch)
    }
}
