use crate::go::packet::gen_members::{GoMember, doc_lines};
use crate::go::packet::gen_packet_fields::PacketField;
use crate::go::{Dec, Form, GoCode, GoFile, GoNames, Slot};
use proto_packet_tree::{Message, MessageField, TypeTag, WithFieldName, WithTypeTag};

/// A field of a message, with its Go name.
#[derive(Copy, Clone, Debug)]
pub(super) struct GoMessageField<'a> {
    pub(super) field: &'a MessageField,
    pub(super) name: &'a str,
}

impl GoMessageField<'_> {
    //! Constants

    /// The number of tags that have a bit in the header of a message.
    const BIT_TAGS: u16 = 64;
}

impl GoMessageField<'_> {
    //! Properties

    /// Gets the tag number.
    pub(super) fn tag(&self) -> u16 {
        self.field.tag_number().get()
    }

    /// Gets the slot of the field, which is absent when the field is.
    ///
    /// # Note
    /// - A boxed field of a type that isn't optional is a pointer, and any other field an option.
    pub(super) fn slot(&self, file: &GoFile<'_>) -> Slot {
        self.slot_at(file, format!("v.{}", self.name).as_str())
    }

    /// Gets the slot of a value of the field at the `place`.
    pub(super) fn slot_at(&self, file: &GoFile<'_>, place: &str) -> Slot {
        let place: String = place.to_string();
        if self.is_pointer(file) {
            Slot::Pointer(place)
        } else {
            Slot::Option(place)
        }
    }

    /// Checks if the field is a pointer, which is nil when the field is absent.
    pub(super) fn is_pointer(&self, file: &GoFile<'_>) -> bool {
        let type_tag: &TypeTag = self.field.type_tag();
        !matches!(type_tag, TypeTag::Option { .. })
            && file.context().is_pointer(self.field.is_boxed(), type_tag)
    }

    /// Checks if the tag number is above the ones that have a bit in the header of a message.
    fn is_high(&self) -> bool {
        self.tag() > Self::BIT_TAGS
    }
}

impl GoMessageField<'_> {
    //! Reading

    /// Writes the `value` code for when the field is present.
    ///
    /// # Note
    /// - The bytes of the field are `b` in the code.
    pub(super) fn when_present(&self, code: &mut GoCode, value: GoCode) {
        let tag: u16 = self.tag();
        code.open(format!("if m.Next() <= {tag} {{").as_str());
        code.open(format!("if b, ok := m.Read({tag}); ok {{").as_str());
        code.join(value);
        code.close();
        code.close();
    }
}

impl GoFile<'_> {
    //! Message

    /// Writes the message.
    pub(crate) fn gen_message(&self, code: &mut GoCode, message: &Message) {
        let type_name: String = GoNames.type_name(message);
        let names: Vec<String> = message
            .fields()
            .iter()
            .map(|field: &MessageField| GoNames.message_field_name(field))
            .collect();
        let fields: Vec<GoMessageField<'_>> = message
            .fields()
            .iter()
            .zip(&names)
            .map(|(field, name)| GoMessageField { field, name })
            .collect();
        code.open(format!("type {type_name} struct {{").as_str());
        let unknown: Vec<String> = vec!["The fields of tags the schema doesn't have.".to_string()];
        let mut members: Vec<GoMember> = fields
            .iter()
            .map(|field: &GoMessageField<'_>| GoMember {
                comments: doc_lines(field.field),
                name: field.name.to_string(),
                rest: self.message_field_type(field, Form::Native),
            })
            .collect();
        members.push(GoMember {
            comments: unknown,
            name: "UnknownFields".to_string(),
            rest: "protopacket.UnknownFields".to_string(),
        });
        self.write_members(code, members.as_slice());
        code.close();
        let mut by_tag: Vec<GoMessageField<'_>> = fields.clone();
        by_tag.sort_by_key(|field: &GoMessageField<'_>| field.tag());
        self.gen_marshal_methods(code, type_name.as_str(), "message");
        self.gen_message_encode(code, type_name.as_str(), &by_tag, Form::Native);
        self.gen_message_decode(code, type_name.as_str(), &by_tag);
        self.gen_message_encode_json(code, type_name.as_str(), &fields);
        self.gen_message_decode_json(code, type_name.as_str(), &fields);
        let described: Vec<PacketField> = fields
            .iter()
            .map(|field: &GoMessageField<'_>| PacketField {
                schema_name: field.field.field_name().to_string(),
                tag: Some(field.tag()),
                name: field.name.to_string(),
            })
            .collect();
        self.gen_packet_fields(code, type_name.as_str(), &described, true);
        self.gen_message_forms(code, message, type_name.as_str(), &by_tag);
    }

    /// Gets the Go type of the `field` in the `form`.
    pub(super) fn message_field_type(&self, field: &GoMessageField<'_>, form: Form) -> String {
        let (is_boxed, type_tag) = (field.field.is_boxed(), field.field.type_tag());
        let member: String = self.form_member_type(form, is_boxed, type_tag);
        if field.is_pointer(self) {
            member
        } else {
            format!("protopacket.Option[{member}]")
        }
    }

    /// Writes the `EncodePacket` method of the message or its builder, in the `form`.
    ///
    /// # Note
    /// - The tags of the present fields are gathered first, since the header holds them.
    pub(super) fn gen_message_encode(
        &self,
        code: &mut GoCode,
        type_name: &str,
        fields: &[GoMessageField<'_>],
        form: Form,
    ) {
        code.start_fn();
        code.blank();
        code.line("// EncodePacket writes the message, with its unknown fields.");
        code.open(
            format!("func (v *{type_name}) EncodePacket(e *protopacket.Encoder) {{").as_str(),
        );
        self.enter(code, "e");
        code.line("low := uint64(0)");
        let high_count: usize = fields
            .iter()
            .filter(|field: &&GoMessageField<'_>| field.is_high())
            .count();
        let high: &str = if high_count > 0 {
            code.line(format!("high := make([]uint16, 0, {high_count})").as_str());
            "high"
        } else {
            "nil"
        };
        for field in fields {
            code.open(format!("if {} {{", field.slot(self).present()).as_str());
            if field.is_high() {
                code.line(format!("high = append(high, {})", field.tag()).as_str());
            } else {
                code.line(format!("low |= 1 << {}", field.tag() - 1).as_str());
            }
            code.close();
        }
        code.line("var m protopacket.MessageWriter");
        code.line(format!("m.Start(e, low, {high}, v.UnknownFields)").as_str());
        for field in fields {
            let slot: Slot = field.slot(self);
            code.open(format!("if {} {{", slot.present()).as_str());
            code.line(format!("m.Field({})", field.tag()).as_str());
            self.encode_message_value(code, field, &slot, form);
            code.close();
        }
        code.line("m.End()");
        code.line("e.Exit()");
        code.close();
    }

    /// Writes the encoding of the value of the present `field` in its `slot`, in the `form`.
    pub(super) fn encode_message_value(
        &self,
        code: &mut GoCode,
        field: &GoMessageField<'_>,
        slot: &Slot,
        form: Form,
    ) {
        let (is_boxed, type_tag) = (field.field.is_boxed(), field.field.type_tag());
        let value: String = slot.value();
        if field.is_pointer(self) {
            self.encode_form(form, code, type_tag, value.as_str());
        } else {
            self.encode_member_form(form, code, is_boxed, type_tag, value.as_str());
        }
    }

    /// Writes the `DecodePacket` method.
    fn gen_message_decode(
        &self,
        code: &mut GoCode,
        type_name: &str,
        fields: &[GoMessageField<'_>],
    ) {
        code.blank();
        code.line(
            "// DecodePacket reads the message from its exact bytes, with the levels left for it.",
        );
        code.open(
            format!("func (v *{type_name}) DecodePacket(b []byte, levels int) error {{").as_str(),
        );
        code.line("var m protopacket.MessageReader");
        code.open("if err := m.Start(b, levels, &v.UnknownFields); err != nil {");
        code.line("return err");
        code.close();
        code.line(format!("*v = {type_name}{{}}").as_str());
        if fields.is_empty() {
            code.line("return m.Finish()");
            code.close();
        } else {
            code.line("return v.decodeFields(&m, levels-1)");
            code.close();
            self.gen_message_decode_fields(code, type_name, fields);
        }
    }

    /// Writes the `decodeFields` method.
    ///
    /// # Note
    /// - JSON uses it for a field that is given by its tag.
    fn gen_message_decode_fields(
        &self,
        code: &mut GoCode,
        type_name: &str,
        fields: &[GoMessageField<'_>],
    ) {
        code.start_fn();
        code.blank();
        code.line(
            "// decodeFields sets the present fields, with the levels left for their values.",
        );
        code.open(
            format!(
                "func (v *{type_name}) decodeFields(m *protopacket.MessageReader, levels int) \
                 error {{"
            )
            .as_str(),
        );
        let dec: Dec<'_> = Dec {
            fail: "return ",
            levels: "levels",
        };
        for field in fields {
            let mut value: GoCode = code.sub();
            let slot: Slot = field.slot(self);
            let (is_boxed, type_tag) = (field.field.is_boxed(), field.field.type_tag());
            if let Some(before) = slot.before_set(self.go_type(type_tag).as_str()) {
                value.line(before.as_str());
            }
            let target: String = slot.value();
            if field.is_pointer(self) {
                self.decode(&mut value, type_tag, "b", target.as_str(), dec, false);
            } else {
                self.decode_member(&mut value, is_boxed, type_tag, "b", target.as_str(), dec);
            }
            if let Some(after) = slot.after_set() {
                value.line(after.as_str());
            }
            field.when_present(code, value);
        }
        code.line("return m.Finish()");
        code.close();
    }

    /// Writes the `EncodeJSON` method.
    fn gen_message_encode_json(
        &self,
        code: &mut GoCode,
        type_name: &str,
        fields: &[GoMessageField<'_>],
    ) {
        code.start_fn();
        code.blank();
        code.line(
            "// EncodeJSON writes the message as JSON, with its unknown fields as base-64 by tag.",
        );
        code.open(
            format!("func (v *{type_name}) EncodeJSON(w *protopacket.JSONWriter) {{").as_str(),
        );
        self.enter(code, "w");
        code.line("w.ObjectStart()");
        for field in fields {
            let slot: Slot = field.slot(self);
            code.open(format!("if {} {{", slot.present()).as_str());
            code.line(format!("w.Key(\"{}\")", field.field.field_name().value()).as_str());
            let (is_boxed, type_tag) = (field.field.is_boxed(), field.field.type_tag());
            if field.is_pointer(self) {
                self.write_json(code, type_tag, slot.value().as_str());
            } else {
                self.write_json_member(code, is_boxed, type_tag, slot.value().as_str());
            }
            code.close();
        }
        code.line("w.UnknownFields(v.UnknownFields)");
        code.line("w.ObjectEnd()");
        code.line("w.Exit()");
        code.close();
    }

    /// Writes the `DecodeJSON` method.
    ///
    /// # Note
    /// - A field is read by its name, or as base-64 bytes by its tag. (ex: `"1": "AQ=="`)
    /// - A field of a type that isn't optional is absent when it is null.
    /// - A tag the schema doesn't have is kept, and a key that is no name and no tag is skipped.
    fn gen_message_decode_json(
        &self,
        code: &mut GoCode,
        type_name: &str,
        fields: &[GoMessageField<'_>],
    ) {
        code.start_fn();
        code.blank();
        code.line("// DecodeJSON reads the message from JSON.");
        code.open(
            format!("func (v *{type_name}) DecodeJSON(r *protopacket.JSONReader) {{").as_str(),
        );
        self.enter(code, "r");
        code.line(format!("*v = {type_name}{{}}").as_str());
        if !fields.is_empty() {
            code.line(format!("var seen [{}]bool", fields.len()).as_str());
        }
        code.open("if r.ObjectStart() {");
        code.open("for r.More() {");
        code.line("switch key := r.Key(); string(key) {");
        for (index, field) in fields.iter().enumerate() {
            let slot: Slot = field.slot(self);
            let (is_boxed, type_tag) = (field.field.is_boxed(), field.field.type_tag());
            code.open(format!("case \"{}\":", field.field.field_name().value()).as_str());
            code.open(format!("if r.Once(&seen[{index}]) {{").as_str());
            if !matches!(type_tag, TypeTag::Option { .. }) {
                code.open("if !r.Null() {");
            }
            if let Some(before) = slot.before_set(self.go_type(type_tag).as_str()) {
                code.line(before.as_str());
            }
            if field.is_pointer(self) {
                self.read_json(code, type_tag, slot.value().as_str());
            } else {
                self.read_json_member(code, is_boxed, type_tag, slot.value().as_str());
            }
            if let Some(after) = slot.after_set() {
                code.line(after.as_str());
            }
            if !matches!(type_tag, TypeTag::Option { .. }) {
                code.close();
            }
            code.close();
            code.end_case();
            let tag: u16 = field.tag();
            code.open(format!("case \"{tag}\":").as_str());
            code.open(format!("if r.Once(&seen[{index}]) {{").as_str());
            code.line(format!("m := r.TaggedField({tag})").as_str());
            code.line("r.FailWith(v.decodeFields(&m, r.Levels()))");
            code.close();
            code.end_case();
        }
        code.open("default:");
        code.open("if tag, ok := protopacket.ParseTag(key); ok {");
        code.line("r.UnknownField(&v.UnknownFields, tag)");
        code.reopen("} else {");
        code.line("r.Skip()");
        code.close();
        code.end_case();
        code.line("}");
        code.close();
        code.close();
        code.line("r.FinishUnknownFields(v.UnknownFields)");
        code.line("r.Exit()");
        code.close();
    }
}
