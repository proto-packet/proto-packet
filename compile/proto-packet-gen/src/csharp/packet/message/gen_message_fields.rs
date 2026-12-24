use crate::csharp::packet::forms::FormNames;
use crate::csharp::{CSharpContext, CSharpField, CSharpGenerator, ViewSource};
use code_gen::WithStatements;
use code_gen::csharp::{Function, SwitchCase, SwitchStatement};

impl CSharpGenerator {
    //! Constants

    /// The runtime interface of the native value and the buffer of a message.
    pub(super) const MESSAGE: &str = "global::ProtoPacket.IMessage";

    /// The runtime interface of the view of a message.
    pub(super) const MESSAGE_VIEW: &str = "global::ProtoPacket.IMessageView";

    /// The name and the C# type of the parameter of a tag number.
    const TAG_NUMBER: (&str, &str) = ("tagNumber", "ushort");
}

impl CSharpGenerator {
    //! Message Fields

    /// Creates the functions that get and remove the fields of a native message.
    pub(super) fn native_field_functions(&self, fields: &[CSharpField]) -> Vec<Function> {
        let unknown: &str =
            "global::ProtoPacket.Codecs.Messages.GetUnknown(_unknownFields, tagNumber)";
        let mut switch: SwitchStatement = SwitchStatement::from("tagNumber");
        for field in fields {
            let absent: &str = if field.is_value_option() {
                "default"
            } else {
                "null"
            };
            switch.add_switch_case(
                SwitchCase::from(field.tag_number().to_string())
                    .with_semi(format!("{} = {absent}", field.ident())),
            );
        }
        switch
            .add_switch_case(SwitchCase::default().with_semi("_unknownFields?.Remove(tagNumber)"));
        vec![
            self.get_field_switch(fields, ViewSource::Native, unknown),
            self.remove_field_function()
                .with_semi("bool isPresent = GetField(tagNumber) is not null")
                .with_statement(switch)
                .with_semi("return isPresent"),
            self.remove_unknown_fields_function()
                .with_semi("_unknownFields?.Clear()"),
        ]
    }

    /// Creates the function that gets the fields of the ref of a message.
    pub(super) fn ref_field_function(&self, fields: &[CSharpField]) -> Function {
        let condition: String = format!(
            "{}.TryGet(_bytes, tagNumber, out {} value)",
            Self::ENCODED_MESSAGES,
            CSharpContext::MEMORY
        );
        let unknown: String =
            CSharpContext::present_or_null(CSharpContext::MEMORY, condition.as_str(), "value");
        self.get_field_switch(fields, ViewSource::Ref, unknown.as_str())
    }

    /// Creates the functions that get and remove the fields of the buffer of a message.
    pub(super) fn buf_field_functions(&self, names: &FormNames) -> Vec<Function> {
        let messages: &str = Self::ENCODED_MESSAGES;
        vec![
            self.get_field_function()
                .with_semi("return AsRef().GetField(tagNumber)"),
            self.remove_field_function()
                .with_semi(format!("return {messages}.Clear(ref _bytes, tagNumber)")),
            self.remove_unknown_fields_function().with_semi(format!(
                "{messages}.ClearUnknown(ref _bytes, {}._knownTags)",
                names.ref_path()
            )),
        ]
    }

    /// Creates the `GetField` function with a case for each of the `fields` of the `source`.
    ///
    /// # Note
    /// - The `unknown` is the C# value of any other field.
    /// - An absent option isn't `null`.
    fn get_field_switch(
        &self,
        fields: &[CSharpField],
        source: ViewSource,
        unknown: &str,
    ) -> Function {
        let mut function: Function = self.get_field_function();
        function.add_literal("return tagNumber switch");
        function.add_literal("{");
        for field in fields {
            let ident: &str = match source {
                ViewSource::Native => field.ident(),
                ViewSource::Ref => field.form_ident(),
            };
            let value: String = if field.is_value_option() {
                format!("{ident} is {{ HasValue: true }} value ? value : null")
            } else {
                ident.to_string()
            };
            function.add_literal(format!("    {} => {value},", field.tag_number()));
        }
        function.add_literal(format!("    _ => {unknown},"));
        function.add_literal("};");
        function
    }

    /// Creates the `GetField` function of a form of a message, without its body.
    fn get_field_function(&self) -> Function {
        self.form_function(
            "GetField",
            "object?",
            &[Self::TAG_NUMBER],
            "Gets the field with the <paramref name=\"tagNumber\"/>, or <c>null</c> if it is absent.",
        )
    }

    /// Creates the `RemoveField` function of a form of a message, without its body.
    fn remove_field_function(&self) -> Function {
        self.form_function(
            "RemoveField",
            "bool",
            &[Self::TAG_NUMBER],
            "Removes the field with the <paramref name=\"tagNumber\"/>. Returns <c>false</c> if it \
             is absent.",
        )
    }

    /// Creates the `RemoveUnknownFields` function of a form of a message, without its body.
    fn remove_unknown_fields_function(&self) -> Function {
        self.form_function(
            "RemoveUnknownFields",
            "void",
            &[],
            "Removes the fields that the type doesn't know.",
        )
    }
}
