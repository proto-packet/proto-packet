use crate::go::packet::gen_members::{GoMember, doc_lines};
use crate::go::packet::gen_packet_fields::PacketField;
use crate::go::{Dec, Form, GoCode, GoFile, GoNames, Slot};
use crate::{FieldLayout, FieldPresence, StructBit, StructLayout};
use proto_packet_tree::{Struct, StructField, TypeTag, WithFieldName, WithTypeTag};

/// A field of a struct, with its layout.
#[derive(Copy, Clone, Debug)]
pub(super) struct GoStructField<'a> {
    pub(super) field: &'a StructField,
    pub(super) layout: FieldLayout,
    pub(super) presence: FieldPresence,
    pub(super) pointer: bool,
}

impl GoFile<'_> {
    //! Struct

    /// Writes the struct.
    pub(crate) fn gen_struct(&self, code: &mut GoCode, structure: &Struct) {
        let type_name: String = GoNames.type_name(structure);
        let layout: StructLayout = StructLayout::new(self.layout(), structure);
        let fields: Vec<GoStructField<'_>> = structure
            .fields()
            .iter()
            .zip(layout.fields().iter().zip(layout.presences()))
            .map(|(field, (field_layout, presence))| GoStructField {
                field,
                layout: *field_layout,
                presence: *presence,
                pointer: self
                    .context()
                    .is_pointer(field.is_boxed(), field.type_tag()),
            })
            .collect();
        let names: Vec<String> = self.struct_field_names(structure);
        code.open(format!("type {type_name} struct {{").as_str());
        let members: Vec<GoMember> = fields
            .iter()
            .zip(&names)
            .map(|(field, name)| GoMember {
                comments: doc_lines(field.field),
                name: name.clone(),
                rest: self.member_type(field.field.is_boxed(), field.field.type_tag()),
            })
            .collect();
        self.write_members(code, members.as_slice());
        code.close();
        self.gen_marshal_methods(code, type_name.as_str(), "struct");
        self.gen_struct_compare(code, type_name.as_str(), &fields, &names);
        let encoded: (&StructLayout, &[GoStructField<'_>], &[String]) = (&layout, &fields, &names);
        self.gen_struct_encode(code, type_name.as_str(), encoded, Form::Native);
        self.gen_struct_decode(code, type_name.as_str(), &layout, &fields, &names);
        self.gen_struct_encode_json(code, type_name.as_str(), &fields, &names);
        self.gen_struct_decode_json(code, type_name.as_str(), &fields, &names);
        let described: Vec<PacketField> = fields
            .iter()
            .zip(&names)
            .map(|(field, name): (&GoStructField<'_>, &String)| PacketField {
                schema_name: field.field.field_name().to_string(),
                tag: None,
                name: name.clone(),
            })
            .collect();
        self.gen_packet_fields(code, type_name.as_str(), &described, false);
        self.gen_struct_forms(code, structure, type_name.as_str(), encoded);
    }

    /// Gets the Go names of the fields of the `structure`.
    pub(crate) fn struct_field_names(&self, structure: &Struct) -> Vec<String> {
        structure
            .fields()
            .iter()
            .map(|field: &StructField| GoNames.struct_field_name(field))
            .collect()
    }

    /// Writes the `Compare` method.
    fn gen_struct_compare(
        &self,
        code: &mut GoCode,
        type_name: &str,
        fields: &[GoStructField<'_>],
        names: &[String],
    ) {
        code.blank();
        code.line("// Compare compares the struct with another, field by field.");
        code.open(format!("func (v *{type_name}) Compare(o *{type_name}) int {{").as_str());
        let compares: Vec<String> = fields
            .iter()
            .zip(names)
            .map(|(field, name)| {
                let (a, b): (String, String) = (format!("v.{name}"), format!("o.{name}"));
                self.compare_member(field.field.is_boxed(), field.field.type_tag(), &a, &b)
            })
            .collect();
        match compares.split_last() {
            None => code.line("return 0"),
            Some((last, rest)) => {
                for compare in rest {
                    code.open(format!("if c := {compare}; c != 0 {{").as_str());
                    code.line("return c");
                    code.close();
                }
                code.line(format!("return {last}").as_str());
            }
        }
        code.close();
    }

    /// Gets the slot of the field at the `place`, if it is optional, and the place of its value,
    /// which is there when it is present.
    pub(super) fn struct_value(
        &self,
        field: &GoStructField<'_>,
        place: &str,
    ) -> (Option<Slot>, String) {
        let place: String = place.to_string();
        match (field.field.type_tag(), field.pointer) {
            (TypeTag::Option { .. }, true) => {
                let slot: Slot = Slot::Pointer(place);
                let value: String = slot.value();
                (Some(slot), value)
            }
            (TypeTag::Option { .. }, false) => {
                let slot: Slot = Slot::Option(place);
                let value: String = slot.value();
                (Some(slot), value)
            }
            (_, true) => (None, format!("(*protopacket.OrZero({place}))")),
            (_, false) => (None, place),
        }
    }

    /// Writes the `EncodePacket` method of the struct or its builder, in the `form`.
    ///
    /// # Note
    /// - The header has the fixed-size fields in their order, then the bits and the end list.
    /// - The tail has the variable-size fields in their order.
    pub(super) fn gen_struct_encode(
        &self,
        code: &mut GoCode,
        type_name: &str,
        (layout, fields, names): (&StructLayout, &[GoStructField<'_>], &[String]),
        form: Form,
    ) {
        code.start_fn();
        code.blank();
        code.line("// EncodePacket writes the struct.");
        code.open(
            format!("func (v *{type_name}) EncodePacket(e *protopacket.Encoder) {{").as_str(),
        );
        self.enter(code, "e");
        if !layout.is_fixed_size() {
            code.line("start := e.Len()");
        }
        for (field, name) in fields.iter().zip(names) {
            if let FieldLayout::Bytes { .. } = field.layout {
                self.encode_struct_field(code, field, format!("v.{name}").as_str(), form);
            }
        }
        self.encode_struct_bits(code, layout, fields, names);
        let tail: Vec<(usize, &GoStructField<'_>, &String)> = fields
            .iter()
            .zip(names)
            .filter_map(|(field, name)| match field.layout {
                FieldLayout::Tail { index, .. } => Some((index, field, name)),
                _ => None,
            })
            .collect();
        if layout.ends_count() > 0 {
            code.line(format!("ends := e.Reserve({})", 4 * layout.ends_count()).as_str());
        }
        for (index, field, name) in tail {
            if index > 0 {
                code.line(format!("e.End(ends, {})", index - 1).as_str());
            }
            self.encode_struct_field(code, field, format!("v.{name}").as_str(), form);
        }
        if !layout.is_fixed_size() {
            code.line("e.Limit(start)");
        }
        code.line("e.Exit()");
        code.close();
    }

    /// Writes the encoding of a field at the `place` in the header or the tail, in the `form`.
    pub(super) fn encode_struct_field(
        &self,
        code: &mut GoCode,
        field: &GoStructField<'_>,
        place: &str,
        form: Form,
    ) {
        let (slot, value): (Option<Slot>, String) = self.struct_value(field, place);
        let type_tag: &TypeTag = field.field.type_tag();
        match (field.presence, slot) {
            (FieldPresence::Required, _) | (_, None) => {
                self.encode_form(form, code, type_tag, value.as_str());
            }
            (FieldPresence::Bit { .. }, Some(slot)) => {
                let base: &TypeTag = field.field.base_type_tag();
                code.open(format!("if {} {{", slot.present()).as_str());
                self.encode_form(form, code, base, value.as_str());
                if let FieldLayout::Bytes { size, .. } = field.layout
                    && size > 0
                {
                    code.reopen("} else {");
                    code.line(format!("e.Zeros({size})").as_str());
                }
                code.close();
            }
            (FieldPresence::Zero | FieldPresence::Empty, Some(slot)) => {
                self.encode_option_form(form, code, field.field.base_type_tag(), &slot);
            }
        }
    }

    /// Writes the bytes of the presence bits and the `bool` values of the struct.
    fn encode_struct_bits(
        &self,
        code: &mut GoCode,
        layout: &StructLayout,
        fields: &[GoStructField<'_>],
        names: &[String],
    ) {
        for bits in layout.bits() {
            let terms: Vec<String> = bits
                .into_iter()
                .map(|bit: StructBit| {
                    self.struct_bit_term(&fields[bit.field()], &names[bit.field()], bit)
                })
                .collect();
            code.line(format!("e.Uint8({})", terms.join(" | ")).as_str());
        }
    }

    /// Gets the term of the `bit` of the `field` with the `name`, in its byte of the bits.
    fn struct_bit_term(&self, field: &GoStructField<'_>, name: &str, bit: StructBit) -> String {
        let value: String = if bit.is_presence() {
            let place: String = format!("v.{name}");
            let (slot, _): (Option<Slot>, String) = self.struct_value(field, place.as_str());
            slot.map(|slot: Slot| slot.present()).unwrap_or_default()
        } else if field.presence == FieldPresence::Required {
            format!("v.{name}")
        } else {
            format!("v.{name}.Valid && v.{name}.Value")
        };
        format!("protopacket.Bit({value}, {})", bit.bit())
    }

    /// Writes the `DecodePacket` method.
    fn gen_struct_decode(
        &self,
        code: &mut GoCode,
        type_name: &str,
        layout: &StructLayout,
        fields: &[GoStructField<'_>],
        names: &[String],
    ) {
        code.start_fn();
        code.blank();
        code.line(
            "// DecodePacket reads the struct from its exact bytes, with the levels left for it.",
        );
        code.open(
            format!("func (v *{type_name}) DecodePacket(b []byte, levels int) error {{").as_str(),
        );
        code.check("protopacket.CheckLevels(levels)", "return ");
        if layout.is_fixed_size() {
            code.check(
                format!("protopacket.CheckLen(b, {})", layout.size()).as_str(),
                "return ",
            );
        } else {
            let check: String = format!(
                "protopacket.CheckTail(b, {}, {})",
                layout.ends_offset(),
                layout.ends_count()
            );
            code.check(check.as_str(), "return ");
        }
        if let Some((last, used)) = layout.partial_bits_byte() {
            let check: String = format!("protopacket.CheckUnusedBits(b[{last}], {used})");
            code.check(check.as_str(), "return ");
        }
        code.line(format!("*v = {type_name}{{}}").as_str());
        let dec: Dec<'_> = Dec {
            fail: "return ",
            levels: "levels-1",
        };
        for (field, name) in fields.iter().zip(names) {
            self.decode_struct_field(code, field, name, dec);
        }
        code.line("return nil");
        code.close();
    }

    /// Writes the decoding of a field from the bytes `b` of the struct.
    fn decode_struct_field(
        &self,
        code: &mut GoCode,
        field: &GoStructField<'_>,
        name: &str,
        dec: Dec<'_>,
    ) {
        let place: String = format!("v.{name}");
        let type_tag: &TypeTag = field.field.type_tag();
        let base: &TypeTag = field.field.base_type_tag();
        let (src, checked): (String, bool) = match field.layout {
            FieldLayout::Bytes { offset, size } => (format!("b[{offset}:{}]", offset + size), true),
            FieldLayout::Bit { offset, bit } => {
                let value: String = format!("protopacket.GetBit(b[{offset}], {bit})");
                match field.presence {
                    FieldPresence::Bit { offset: p, bit: q } => {
                        code.open(format!("if protopacket.GetBit(b[{p}], {q}) {{").as_str());
                        code.line(format!("{place}.Value = {value}").as_str());
                        code.line(format!("{place}.Valid = true").as_str());
                        code.reopen(
                            format!(
                                "}} else if err := protopacket.CheckAbsentBit(b[{offset}], {bit}); \
                                 err != nil {{"
                            )
                            .as_str(),
                        );
                        code.line("return err");
                        code.close();
                    }
                    _ => code.line(format!("{place} = {value}").as_str()),
                }
                return;
            }
            FieldLayout::Tail { ends, count, index } => {
                if count == 0 {
                    (format!("b[{ends}:]"), false)
                } else {
                    let ends: String = format!("b[{ends}:]");
                    (
                        format!("protopacket.Element({ends}, {}, {index})", count + 1),
                        false,
                    )
                }
            }
        };
        let go_base: String = self.go_type(base);
        match field.presence {
            FieldPresence::Required => {
                if field.pointer {
                    code.line(format!("{place} = new({go_base})").as_str());
                    let value: String = format!("(*{place})");
                    self.decode(code, type_tag, src.as_str(), value.as_str(), dec, checked);
                } else {
                    self.decode(code, type_tag, src.as_str(), place.as_str(), dec, checked);
                }
            }
            FieldPresence::Bit { offset, bit } => {
                let slot: Slot = if field.pointer {
                    Slot::Pointer(place)
                } else {
                    Slot::Option(place)
                };
                code.open(format!("if protopacket.GetBit(b[{offset}], {bit}) {{").as_str());
                if let Some(before) = slot.before_set(go_base.as_str()) {
                    code.line(before.as_str());
                }
                self.decode(
                    code,
                    base,
                    src.as_str(),
                    slot.value().as_str(),
                    dec,
                    checked,
                );
                if let Some(after) = slot.after_set() {
                    code.line(after.as_str());
                }
                let absent: &str = if checked { "CheckZeros" } else { "CheckEmpty" };
                code.reopen(
                    format!("}} else if err := protopacket.{absent}({src}); err != nil {{")
                        .as_str(),
                );
                code.line("return err");
                code.close();
            }
            FieldPresence::Zero | FieldPresence::Empty => {
                let slot: Slot = Slot::Option(place);
                self.decode_option(code, base, src.as_str(), &slot, dec, checked);
            }
        }
    }

    /// Writes the `EncodeJSON` method.
    fn gen_struct_encode_json(
        &self,
        code: &mut GoCode,
        type_name: &str,
        fields: &[GoStructField<'_>],
        names: &[String],
    ) {
        code.start_fn();
        code.blank();
        code.line("// EncodeJSON writes the struct as JSON, without its absent fields.");
        code.open(
            format!("func (v *{type_name}) EncodeJSON(w *protopacket.JSONWriter) {{").as_str(),
        );
        self.enter(code, "w");
        code.line("w.ObjectStart()");
        for (field, name) in fields.iter().zip(names) {
            let key: String = format!("w.Key(\"{}\")", field.field.field_name().value());
            let place: String = format!("v.{name}");
            let (slot, value): (Option<Slot>, String) = self.struct_value(field, place.as_str());
            match slot {
                None => {
                    code.line(key.as_str());
                    self.write_json(code, field.field.type_tag(), value.as_str());
                }
                Some(slot) => {
                    code.open(format!("if {} {{", slot.present()).as_str());
                    code.line(key.as_str());
                    self.write_json(code, field.field.base_type_tag(), value.as_str());
                    code.close();
                }
            }
        }
        code.line("w.ObjectEnd()");
        code.line("w.Exit()");
        code.close();
    }

    /// Writes the `DecodeJSON` method.
    ///
    /// # Note
    /// - A struct is an object of its fields by name, or an array of them like Rust reads it.
    fn gen_struct_decode_json(
        &self,
        code: &mut GoCode,
        type_name: &str,
        fields: &[GoStructField<'_>],
        names: &[String],
    ) {
        code.start_fn();
        code.blank();
        code.line("// DecodeJSON reads the struct from JSON, as an object of its fields or an array of them.");
        code.open(
            format!("func (v *{type_name}) DecodeJSON(r *protopacket.JSONReader) {{").as_str(),
        );
        self.enter(code, "r");
        code.line(format!("*v = {type_name}{{}}").as_str());
        code.open("if r.FieldsStart() {");
        self.read_struct_json_array(code, fields, names);
        code.reopen("} else {");
        self.read_struct_json_object(code, fields, names);
        code.close();
        code.line("r.Exit()");
        code.close();
    }

    /// Writes the JSON reading of the array of the struct's fields, after its start.
    ///
    /// # Note
    /// - Every field is there, in the order they are declared.
    /// - An optional field is null when it is absent, unless its base type is optional.
    fn read_struct_json_array(
        &self,
        code: &mut GoCode,
        fields: &[GoStructField<'_>],
        names: &[String],
    ) {
        let count: usize = fields.len();
        for (index, (field, name)) in fields.iter().zip(names).enumerate() {
            code.open(format!("if r.Field({index}, {count}) {{").as_str());
            let (is_boxed, type_tag) = (field.field.is_boxed(), field.field.type_tag());
            self.read_json_member(code, is_boxed, type_tag, format!("v.{name}").as_str());
            code.close();
        }
        code.line(format!("r.FieldsEnd({count})").as_str());
    }

    /// Writes the JSON reading of the object of the struct's fields.
    ///
    /// # Note
    /// - A field that isn't optional can't be missing, and a key of another name is skipped.
    /// - An optional field of a type that isn't optional is absent when it is null.
    fn read_struct_json_object(
        &self,
        code: &mut GoCode,
        fields: &[GoStructField<'_>],
        names: &[String],
    ) {
        if !fields.is_empty() {
            code.line(format!("var seen [{}]bool", fields.len()).as_str());
        }
        code.open("if r.ObjectStart() {");
        code.open("for r.More() {");
        if fields.is_empty() {
            code.line("r.Key()");
            code.line("r.Skip()");
        } else {
            code.line("switch string(r.Key()) {");
            for (index, (field, name)) in fields.iter().zip(names).enumerate() {
                code.open(format!("case \"{}\":", field.field.field_name().value()).as_str());
                if field.presence == FieldPresence::Required {
                    code.open(format!("if r.Once(&seen[{index}]) {{").as_str());
                    let (is_boxed, type_tag) = (field.field.is_boxed(), field.field.type_tag());
                    self.read_json_member(code, is_boxed, type_tag, format!("v.{name}").as_str());
                    code.close();
                } else {
                    self.read_struct_option_json(code, field, name, index);
                }
                code.end_case();
            }
            code.open("default:");
            code.line("r.Skip()");
            code.end_case();
            code.line("}");
        }
        code.close();
        code.close();
        for (index, field) in fields.iter().enumerate() {
            if field.presence == FieldPresence::Required {
                let name: &str = field.field.field_name().value();
                code.line(format!("r.Require(seen[{index}], \"{name}\")").as_str());
            }
        }
    }

    /// Writes the JSON reading of an optional field.
    ///
    /// # Note
    /// - A null value of a type that isn't optional leaves the field absent.
    /// - A field that was already seen, even as null, can't be read again.
    fn read_struct_option_json(
        &self,
        code: &mut GoCode,
        field: &GoStructField<'_>,
        name: &str,
        index: usize,
    ) {
        let place: String = format!("v.{name}");
        let base: &TypeTag = field.field.base_type_tag();
        let slot: Slot = if field.pointer {
            Slot::Pointer(place)
        } else {
            Slot::Option(place)
        };
        code.open(format!("if r.Once(&seen[{index}]) {{").as_str());
        if matches!(base, TypeTag::Option { .. }) {
            self.read_json_present(code, base, &slot, self.go_type(base).as_str());
        } else {
            code.open("if !r.Null() {");
            self.read_json_present(code, base, &slot, self.go_type(base).as_str());
            code.close();
        }
        code.close();
    }
}
