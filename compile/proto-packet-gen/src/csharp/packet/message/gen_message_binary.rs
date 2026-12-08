use crate::csharp::{CSharpContext, CSharpField, CSharpGenerator};
use code_gen::csharp::{Function, IfStatement, SwitchCase, SwitchStatement, WhileLoop};
use code_gen::{Block, WithStatements};

impl CSharpGenerator {
    //! Constants

    /// The most tag number of a field with a bit of the message header.
    const BIT_TAGS: u16 = 64;
}

impl CSharpGenerator {
    //! Message Write

    /// Generates the `Write` function of the codec of a message with the `fields`.
    ///
    /// # Note
    /// - The fields are written in the order of their tag numbers, with the unknown fields.
    pub(super) fn gen_message_write(
        &self,
        context: &CSharpContext,
        fields: &[CSharpField],
        type_path: &str,
    ) -> Function {
        let mut fields: Vec<&CSharpField> = fields.iter().collect();
        fields.sort_by_key(|field: &&CSharpField| field.tag_number());
        let mut function: Function = self.codec_write(type_path).with_semi(Self::BELOW);
        let bits: &str = self.add_tag_bits(&mut function, &fields);
        let high: &str = self.add_high_tags(&mut function, &fields);
        function.add_semi(format!(
            "global::ProtoPacket.Codecs.MessageWriter message = \
             global::ProtoPacket.Codecs.MessageWriter.Begin(ref writer, {bits}, {high}, \
             value._unknownFields)"
        ));
        for (index, field) in fields.iter().enumerate() {
            let local: String = format!("value{index}");
            let binding: String = field.binding(context, "value", local.as_str());
            let codec: String = context.codec_of(field.value_tag());
            let block: Block = Block::default()
                .with_semi(format!("message.Field(ref writer, {})", field.tag_number()))
                .with_semi(format!("{codec}.Write(ref writer, {local}, levels)"));
            function.add_statement(IfStatement::from(binding).with_success_statements(block));
        }
        function.with_semi("message.End(ref writer)")
    }

    /// Adds the statements that set the tag bits of the present `fields` to the `function`.
    ///
    /// # Note
    /// - Returns the C# value of the bits.
    fn add_tag_bits(&self, function: &mut Function, fields: &[&CSharpField]) -> &'static str {
        let low: Vec<&&CSharpField> = fields
            .iter()
            .filter(|field: &&&CSharpField| field.tag_number() <= Self::BIT_TAGS)
            .collect();
        if low.is_empty() {
            return "0";
        }
        function.add_semi("ulong bits = 0");
        for field in low {
            let shift: u16 = field.tag_number() - 1;
            let presence: String = field.presence("value");
            function.add_semi(format!("bits |= {presence} ? 1UL << {shift} : 0"));
        }
        "bits"
    }

    /// Adds the statements that list the tags above 64 of the present `fields` to the `function`.
    ///
    /// # Note
    /// - Returns the C# value of the tags.
    fn add_high_tags(&self, function: &mut Function, fields: &[&CSharpField]) -> &'static str {
        let high: Vec<&&CSharpField> = fields
            .iter()
            .filter(|field: &&&CSharpField| field.tag_number() > Self::BIT_TAGS)
            .collect();
        if high.is_empty() {
            return "default";
        }
        function.add_semi(format!(
            "global::System.Span<ushort> highTags = stackalloc ushort[{}]",
            high.len()
        ));
        function.add_semi("int highCount = 0");
        for field in high {
            let set: String = format!("highTags[highCount++] = {}", field.tag_number());
            function.add_statement(
                IfStatement::from(field.presence("value"))
                    .with_success_statements(Block::default().with_semi(set)),
            );
        }
        "highTags[..highCount]"
    }
}

impl CSharpGenerator {
    //! Message Read

    /// Generates the `Read` function of the codec of a message with the `fields`.
    ///
    /// # Note
    /// - A field the type doesn't know is kept as an unknown field.
    pub(super) fn gen_message_read(
        &self,
        context: &CSharpContext,
        fields: &[CSharpField],
        type_path: &str,
    ) -> Function {
        let unknown: &str = "global::ProtoPacket.Codecs.Messages.AddUnknown(ref \
                             result._unknownFields, tag, field)";
        let mut switch: SwitchStatement = SwitchStatement::from("tag");
        for field in fields {
            let read: String = format!(
                "{}.Read(field, levels)",
                context.codec_of(field.value_tag())
            );
            let value: String = if field.is_value_option() {
                let value_type: String = context.type_of(field.value_tag());
                format!("new global::ProtoPacket.Option<{value_type}>({read})")
            } else {
                read
            };
            switch.add_switch_case(
                SwitchCase::from(field.tag_number().to_string())
                    .with_semi(format!("result.{} = {value}", field.ident())),
            );
        }
        switch.add_switch_case(SwitchCase::default().with_semi(unknown));
        let condition: String = format!("fields.Next(out ushort tag, out {} field)", Self::BYTES);
        self.codec_read(type_path)
            .with_semi(Self::BELOW)
            .with_semi(format!("{type_path} result = new {type_path}()"))
            .with_semi(
                "global::ProtoPacket.Codecs.MessageReader fields = new \
                 global::ProtoPacket.Codecs.MessageReader(source)",
            )
            .with_statement(WhileLoop::from(condition).with_statement(switch))
            .with_semi("return result")
    }
}
