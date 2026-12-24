use crate::Docs;
use crate::typescript::{FileContext, ScriptCode, ScriptExpr};
use proto_packet_tree::{
    FieldNameRef, Message, MessageField, TypeTag, WithConfig, WithFieldName, WithTypeTag,
};

/// A field of a message, while its code is generated.
pub(super) struct Member<'a> {
    /// The field.
    pub(super) field: &'a MessageField,

    /// The name in the code.
    pub(super) name: String,

    /// The tag number.
    pub(super) tag: u16,
}

impl Member<'_> {
    //! Properties

    /// Gets the value of the field of `value`. (ex: `value.x`)
    fn value(&self) -> String {
        format!("value.{}", self.name)
    }
}

impl FileContext<'_> {
    //! Message Types

    /// Writes the type of the `message` with the `name`.
    ///
    /// # Note
    /// - Each field is an optional property, which is `undefined` when absent.
    /// - The unknown fields are kept in `$unknown`, which no field can be named.
    pub(crate) fn gen_message_type(
        &mut self,
        code: &mut ScriptCode,
        name: &str,
        message: &Message,
    ) {
        code.open(format!("export interface {name} {{"));
        for (index, field) in message.fields().iter().enumerate() {
            let native: String = self.native_type(field.type_tag());
            let prefix: String = format!("{}?: ", self.generator().field_name(field));
            let doc: Vec<String> = ScriptCode::doc_lines(&Docs::of_member(field));
            Self::gen_member_doc(code, index, doc.as_slice());
            code.annotated(
                prefix.as_str(),
                format!("{native} | undefined").as_str(),
                ";",
            );
        }
        let doc: [String; 1] = [
            "The fields with tag numbers no field of the type has, in the order of their tags."
                .to_string(),
        ];
        let line: &str = "$unknown?: pp.UnknownField[] | undefined;";
        Self::gen_member(code, message.fields().len(), &doc, line);
        code.close("}");
    }
}

impl FileContext<'_> {
    //! Message Codecs

    /// Generates the codec of the `message` with the `name`, after the `prefix`.
    ///
    /// # Note
    /// - The fields are their schema names and tags, with `?`, or `??` when of an option.
    pub(crate) fn gen_message_codec(
        &mut self,
        prefix: &str,
        name: &str,
        message: &Message,
    ) -> String {
        let members: Vec<Member<'_>> = self.message_members(message);
        let mut code: ScriptCode = ScriptCode::default();
        let is_broken: bool = code.open_declaration(prefix, "pp.message({");
        let fields: Vec<String> = members
            .iter()
            .map(|member: &Member| {
                let suffix: &str = match member.field.type_tag() {
                    TypeTag::Option { .. } => "??",
                    _ => "?",
                };
                let property: String = self.property_suffix(member.field);
                let name: FieldNameRef<'_> = member.field.field_name();
                format!("'{name}:{}{suffix}{property}'", member.tag)
            })
            .collect();
        code.array("fields: ", fields.as_slice(), ",");
        let reference: String = self.generator().form_name(message, "Ref");
        code.line(format!("ref: () => {reference},"));
        let mut by_tag: Vec<&Member<'_>> = members.iter().collect();
        by_tag.sort_by_key(|member: &&Member| member.tag);
        self.gen_message_write(&mut code, name, by_tag.as_slice());
        self.gen_message_read(&mut code, name, by_tag.as_slice());
        self.gen_message_check(&mut code, by_tag.as_slice());
        self.gen_message_to_json(&mut code, name, members.as_slice());
        self.gen_message_read_fields(&mut code, members.as_slice());
        code.close_declaration(is_broken, "});");
        code.into()
    }

    /// Gets the end of the description of the `field`, which has the name of its property when it
    /// isn't the schema name. (ex: `=drawingId`)
    pub(super) fn property_suffix<F>(&self, field: &F) -> String
    where
        F: WithFieldName + WithConfig,
    {
        let property: String = self.generator().field_name(field);
        if field.field_name() == property.as_str() {
            String::default()
        } else {
            format!("={property}")
        }
    }

    /// Gets the members of the fields of the `message`.
    pub(super) fn message_members<'a>(&self, message: &'a Message) -> Vec<Member<'a>> {
        message
            .fields()
            .iter()
            .map(|field: &MessageField| Member {
                field,
                name: self.generator().field_name(field),
                tag: field.tag_number().get(),
            })
            .collect()
    }

    /// Writes the `write` function of a message with the `name` and the `members` in tag order.
    ///
    /// # Note
    /// - The present fields are added first, so the header is written before their values.
    fn gen_message_write(&mut self, code: &mut ScriptCode, name: &str, members: &[&Member]) {
        code.open("write(w, value, levels) {");
        code.line("pp.checkValue(value, levels);");
        let tags: String = format!("{name}.tags");
        let writer: ScriptExpr =
            ScriptExpr::call("new pp.MessageWriter", &["w", "value.$unknown", &tags]);
        code.assign("const m = ", &writer, ";");
        for member in members {
            let condition: String = format!("{} !== undefined", member.value());
            code.if_statement(
                condition.as_str(),
                format!("m.add({});", member.tag).as_str(),
            );
        }
        code.line("m.begin();");
        for member in members {
            let value: String = member.value();
            code.open_if(format!("{value} !== undefined").as_str());
            code.line(format!("m.field({});", member.tag));
            self.write_value(code, member.field.type_tag(), value.as_str());
            code.close("}");
        }
        code.line("m.finish();");
        code.close("},");
    }

    /// Writes the `read` function of a message with the `name` and the `members` in tag order.
    ///
    /// # Note
    /// - A field is a property only when it is present.
    fn gen_message_read(&mut self, code: &mut ScriptCode, name: &str, members: &[&Member]) {
        code.open("read(r, start, end, levels) {");
        code.line("pp.checkLevels(levels);");
        code.line("const m = new pp.MessageReader(r, start, end);");
        code.line(format!(
            "const value{} = {{}};",
            self.annotation(format!(": {name}").as_str())
        ));
        code.open("while (m.next()) {");
        if members.is_empty() {
            code.line("m.unknown();");
        } else {
            code.open("switch (m.tag) {");
            for member in members {
                code.open(format!("case {}:", member.tag));
                let type_tag: &TypeTag = member.field.type_tag();
                let read: ScriptExpr = match self.fixed_size(type_tag) {
                    Some(size) => {
                        let start: String = format!("m.fixed({size})");
                        self.read_value(type_tag, start.as_str(), "m.end")
                    }
                    None => self.read_value(type_tag, "m.start", "m.end"),
                };
                code.assign(format!("{} = ", member.value()).as_str(), &read, ";");
                code.line("break;");
                code.outdent();
            }
            code.open("default:");
            code.line("m.unknown();");
            code.outdent();
            code.close("}");
        }
        code.close("}");
        code.line("return m.finish(value);");
        code.close("},");
    }

    /// Writes the `check` function of a message with the `members` in tag order.
    ///
    /// # Note
    /// - The bytes are checked like `read` checks them, without reading the values.
    /// - A field whose bytes are always valid has no case, like an unknown field.
    fn gen_message_check(&mut self, code: &mut ScriptCode, members: &[&Member]) {
        let mut cases: Vec<(u16, ScriptExpr)> = Vec::default();
        for member in members {
            let type_tag: &TypeTag = member.field.type_tag();
            let check: Option<ScriptExpr> = match self.fixed_size(type_tag) {
                Some(size) => {
                    let start: String = format!("m.fixed({size})");
                    let check: Option<ScriptExpr> =
                        self.check_value(type_tag, start.as_str(), "m.end");
                    Some(check.unwrap_or_else(|| ScriptExpr::text(start)))
                }
                None => self.check_value(type_tag, "m.start", "m.end"),
            };
            if let Some(check) = check {
                cases.push((member.tag, check));
            }
        }
        code.open("check(r, start, end, levels) {");
        code.line("pp.checkLevels(levels);");
        code.line("const m = new pp.MessageReader(r, start, end);");
        if cases.is_empty() {
            code.line("while (m.next()) {}");
        } else {
            code.open("while (m.next()) {");
            code.open("switch (m.tag) {");
            for (tag, check) in cases {
                code.open(format!("case {tag}:"));
                code.expr("", &check, ";");
                code.line("break;");
                code.outdent();
            }
            code.close("}");
            code.close("}");
        }
        code.close("},");
    }

    /// Writes the `toJson` function of a message with the `name` and the `members`.
    ///
    /// # Note
    /// - A field is named by its schema name, and an absent field is left out.
    /// - The unknown fields go after the fields, named by their tags.
    fn gen_message_to_json(&mut self, code: &mut ScriptCode, name: &str, members: &[Member]) {
        code.open("toJson(value) {");
        let json: &str = if members.is_empty() {
            "''"
        } else {
            code.line("let json = '';");
            "json"
        };
        for member in members {
            let codec: String = self.codec(member.field.type_tag());
            let value: String = member.value();
            let field_name: &str = member.field.field_name().value();
            code.open_if(format!("{value} !== undefined").as_str());
            code.assign(
                "json += ",
                &Self::field_json(field_name, &codec, &value),
                ";",
            );
            code.close("}");
        }
        let tags: String = format!("{name}.tags");
        let message_json: ScriptExpr =
            ScriptExpr::call("pp.messageJson", &[json, "value.$unknown", &tags]);
        code.expr("return ", &message_json, ";");
        code.close("},");
    }

    /// Writes the `readFields` function of a message with the `members`.
    fn gen_message_read_fields(&mut self, code: &mut ScriptCode, members: &[Member]) {
        if members.is_empty() {
            code.open("readFields() {");
            code.line("return {};");
            code.close("},");
            return;
        }
        code.open("readFields(f, levels) {");
        let properties: Vec<(String, ScriptExpr)> = members
            .iter()
            .enumerate()
            .map(|(index, member): (usize, &Member)| {
                let codec: String = self.codec(member.field.type_tag());
                let field: String = format!("f[{index}]");
                let value: ScriptExpr = ScriptExpr::call("pp.field", &[&codec, &field, "levels"]);
                (member.name.clone(), value)
            })
            .collect();
        code.object_expr("return ", properties.as_slice(), ";");
        code.close("},");
    }
}
