use crate::csharp::{CSharpContext, CSharpField, CSharpGenerator, ValueForm};
use code_gen::csharp::{Function, IfStatement, SwitchCase, SwitchStatement, WhileLoop};
use code_gen::{Block, WithStatements};

impl CSharpGenerator {
    //! Constants

    /// The most tag number of a field with a bit of the message header.
    const BIT_TAGS: u16 = 64;

    /// The statement that starts reading the fields of a message.
    const MESSAGE_READER: &str = "global::ProtoPacket.Codecs.MessageReader fields = new \
                                  global::ProtoPacket.Codecs.MessageReader(source)";
}

impl CSharpGenerator {
    //! Message Write

    /// Generates the `Write` function of the codec of a message with the `fields`.
    pub(super) fn gen_message_write(
        &self,
        context: &CSharpContext,
        fields: &[CSharpField],
        type_path: &str,
    ) -> Function {
        let mut function: Function = self.codec_write(type_path);
        self.add_message_write(&mut function, context, fields, ValueForm::Native);
        function
    }

    /// Adds the statements that write a message of the `form` with the `fields` to the
    /// `function`.
    ///
    /// # Note
    /// - The fields are written in the order of their tag numbers, with the unknown fields.
    pub(super) fn add_message_write(
        &self,
        function: &mut Function,
        context: &CSharpContext,
        fields: &[CSharpField],
        form: ValueForm,
    ) {
        let mut fields: Vec<&CSharpField> = fields.iter().collect();
        fields.sort_by_key(|field: &&CSharpField| field.tag_number());
        function.add_semi(Self::BELOW);
        let bits: &str = self.add_tag_bits(function, &fields, form);
        let high: &str = self.add_high_tags(function, &fields, form);
        let unknown: &str = match form {
            ValueForm::Native => "value._unknownFields",
            ValueForm::Builder => "value.UnknownFields",
        };
        function.add_semi(format!(
            "global::ProtoPacket.Codecs.MessageWriter message = \
             global::ProtoPacket.Codecs.MessageWriter.Begin(ref writer, {bits}, {high}, {unknown})"
        ));
        for (index, field) in fields.iter().enumerate() {
            let local: String = format!("value{index}");
            let binding: String = field.form_binding(context, form, "value", local.as_str());
            let write: String = self.write_call(
                form,
                field.value_encoder(context, form).as_str(),
                field.value_type(context, form).as_str(),
                local.as_str(),
            );
            let block: Block = Block::default()
                .with_semi(format!("message.Field(ref writer, {})", field.tag_number()))
                .with_semi(write);
            function.add_statement(IfStatement::from(binding).with_success_statements(block));
        }
        function.add_semi("message.End(ref writer)");
    }

    /// Adds the statements that set the tag bits of the present `fields` of the `form` to the
    /// `function`.
    ///
    /// # Note
    /// - Returns the C# value of the bits.
    fn add_tag_bits(
        &self,
        function: &mut Function,
        fields: &[&CSharpField],
        form: ValueForm,
    ) -> &'static str {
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
            let presence: String = field.form_presence(form, "value");
            function.add_semi(format!("bits |= {presence} ? 1UL << {shift} : 0"));
        }
        "bits"
    }

    /// Adds the statements that list the tags above 64 of the present `fields` of the `form` to
    /// the `function`.
    ///
    /// # Note
    /// - Returns the C# value of the tags.
    fn add_high_tags(
        &self,
        function: &mut Function,
        fields: &[&CSharpField],
        form: ValueForm,
    ) -> &'static str {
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
                IfStatement::from(field.form_presence(form, "value"))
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
            .with_semi(Self::MESSAGE_READER)
            .with_statement(WhileLoop::from(condition).with_statement(switch))
            .with_semi("return result")
    }

    /// Generates the `Validate` function of the codec of a message with the `fields`.
    ///
    /// # Note
    /// - The bytes are checked like they are read, without reading the values.
    /// - A field the type doesn't know is valid.
    pub(super) fn gen_message_validate(
        &self,
        context: &CSharpContext,
        fields: &[CSharpField],
    ) -> Function {
        let function: Function = self
            .codec_validate()
            .with_semi(Self::BELOW)
            .with_semi(Self::MESSAGE_READER);
        if fields.is_empty() {
            return function.with_statement(WhileLoop::from("fields.Next(out _, out _)"));
        }
        let mut switch: SwitchStatement = SwitchStatement::from("tag");
        for field in fields {
            switch.add_switch_case(SwitchCase::from(field.tag_number().to_string()).with_semi(
                format!(
                    "{}.Validate(field, levels)",
                    context.ref_codec_of(field.value_tag())
                ),
            ));
        }
        let condition: String = format!("fields.Next(out ushort tag, out {} field)", Self::BYTES);
        function.with_statement(WhileLoop::from(condition).with_statement(switch))
    }
}
