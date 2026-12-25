use crate::csharp::{CSharpContext, CSharpField, CSharpGenerator};
use code_gen::csharp::{Function, IfStatement};
use code_gen::{Block, WithStatements};

impl CSharpGenerator {
    //! Struct JSON

    /// Generates the `ReadJson` function of the codec of a struct with the `fields`.
    ///
    /// # Note
    /// - A struct is an object of its fields, or an array of them in declaration order.
    /// - A property that isn't a field is skipped.
    /// - A field that isn't optional must be present.
    pub(super) fn gen_struct_read_json(
        &self,
        context: &CSharpContext,
        fields: &[CSharpField],
        type_path: &str,
    ) -> Function {
        let mut function: Function = self
            .codec_read_json(type_path)
            .with_semi(Self::BELOW)
            .with_statement(self.struct_json_array_read(context, fields, type_path));
        let skip: Block = Block::default().with_semi("reader.Skip()");
        self.add_json_fields_read(&mut function, context, fields, &[], skip);
        let values: Vec<String> = fields
            .iter()
            .enumerate()
            .map(|(index, field): (usize, &CSharpField)| self.json_field_value(field, index))
            .collect();
        self.add_new_value(&mut function, type_path, fields, values, None);
        function
    }

    /// Gets the statement that reads and returns a struct that is a JSON array of its `fields`.
    fn struct_json_array_read(
        &self,
        context: &CSharpContext,
        fields: &[CSharpField],
        type_path: &str,
    ) -> IfStatement {
        let json_read: &str = Self::JSON_READ;
        let members: Vec<String> = fields
            .iter()
            .map(|field: &CSharpField| {
                format!(
                    "{} = {json_read}.Field<{}, {}>(ref reader, levels)",
                    field.ident(),
                    field.property_type(context),
                    field.property_codec(context)
                )
            })
            .collect();
        let head: String = format!("{type_path} fields =");
        let block: Block = Block::default()
            .with_statement(self.initializer(head.as_str(), type_path, members))
            .with_semi(format!("{json_read}.EndFields(ref reader)"))
            .with_semi("return fields");
        IfStatement::from("reader.TokenType == global::System.Text.Json.JsonTokenType.StartArray")
            .with_success_statements(block)
    }
}
