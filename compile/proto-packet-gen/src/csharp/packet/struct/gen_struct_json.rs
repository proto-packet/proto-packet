use crate::csharp::{CSharpContext, CSharpField, CSharpGenerator};
use code_gen::csharp::Function;
use code_gen::{Block, WithStatements};

impl CSharpGenerator {
    //! Struct JSON

    /// Generates the `ReadJson` function of the codec of a struct with the `fields`.
    ///
    /// # Note
    /// - A property that isn't a field is skipped.
    /// - A field that isn't optional must be present.
    pub(super) fn gen_struct_read_json(
        &self,
        context: &CSharpContext,
        fields: &[CSharpField],
        type_path: &str,
    ) -> Function {
        let mut function: Function = self.codec_read_json(type_path);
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
}
