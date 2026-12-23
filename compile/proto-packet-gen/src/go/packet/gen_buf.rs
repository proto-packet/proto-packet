use crate::go::packet::gen_message::GoMessageField;
use crate::go::packet::gen_struct::GoStructField;
use crate::go::packet::gen_variant::GoCase;
use crate::go::{Form, GoCode, GoFile, GoNames, Slot};
use crate::{FieldLayout, FieldPresence};
use proto_packet_tree::{WithCaseName, WithFieldName, WithTypeTag};

impl GoFile<'_> {
    //! Bufs

    /// Writes the buf of the `kind` of type with the `type_name`, and its constructors.
    fn gen_buf_type(&self, code: &mut GoCode, type_name: &str, kind: &str, is_variant: bool) {
        let buf_name: String = GoNames.buf_name(type_name);
        let ref_name: String = GoNames.ref_name(type_name);
        code.blank();
        code.line(
            format!(
                "// {buf_name} owns the encoded bytes of a [{type_name}], \
                 which its setters change."
            )
            .as_str(),
        );
        code.open(format!("type {buf_name} struct {{").as_str());
        code.line("b []byte");
        code.close();
        code.blank();
        code.line(
            format!(
                "// New{buf_name} checks the bytes of a {kind}, and gets a buf of a copy of them."
            )
            .as_str(),
        );
        code.open(format!("func New{buf_name}(b []byte) ({buf_name}, error) {{").as_str());
        code.line(format!("r, err := New{ref_name}(b)").as_str());
        code.open("if err != nil {");
        code.line(format!("return {buf_name}{{}}, err").as_str());
        code.close();
        code.line("return r.Buf(), nil");
        code.close();
        code.blank();
        code.line(format!("// {buf_name}Of encodes the {kind} into a buf.").as_str());
        if is_variant {
            code.open(format!("func {buf_name}Of(v {type_name}) ({buf_name}, error) {{").as_str());
            code.line("b, err := protopacket.MarshalVariant(v)");
        } else {
            code.open(format!("func {buf_name}Of(v *{type_name}) ({buf_name}, error) {{").as_str());
            code.line("b, err := v.MarshalBinary()");
        }
        code.open("if err != nil {");
        code.line(format!("return {buf_name}{{}}, err").as_str());
        code.close();
        code.line(format!("return {buf_name}{{b: b}}, nil").as_str());
        code.close();
        let receiver: String = format!("func (b *{buf_name})");
        code.blank();
        code.line("// Ref gets a view of the bytes, until a setter changes them.");
        code.open(format!("{receiver} Ref() {ref_name} {{").as_str());
        code.line(format!("return {ref_name}(b.b)").as_str());
        code.close();
        let view_name: String = GoNames.view_name(type_name);
        code.blank();
        code.line("// View gets a shared view of the bytes, until a setter changes them.");
        code.open(format!("{receiver} View() {view_name} {{").as_str());
        code.line("return b.Ref().View()");
        code.close();
        code.blank();
        code.line(format!("// Decode decodes the {kind}.").as_str());
        code.open(format!("{receiver} Decode() {type_name} {{").as_str());
        code.line("return b.Ref().Decode()");
        code.close();
        code.blank();
        code.line("// MarshalBinary gets a copy of the bytes.");
        code.open(format!("{receiver} MarshalBinary() ([]byte, error) {{").as_str());
        code.line("return protopacket.Clone(b.b), nil");
        code.close();
        code.blank();
        code.line("// AppendBinary appends the bytes.");
        code.open(format!("{receiver} AppendBinary(dst []byte) ([]byte, error) {{").as_str());
        code.line("return append(dst, b.b...), nil");
        code.close();
    }

    /// Writes the end of a setter, which returns the error of the encoding of its value.
    fn finish_value(code: &mut GoCode) {
        code.line("value, err := e.Finish(nil)");
        code.open("if err != nil {");
        code.line("return err");
        code.close();
    }
}

impl GoFile<'_> {
    //! Struct Bufs

    /// Writes the buf and the mut of the struct with the `type_name`.
    pub(super) fn gen_struct_bufs(
        &self,
        code: &mut GoCode,
        type_name: &str,
        fields: &[GoStructField<'_>],
        names: &[String],
    ) {
        self.gen_buf_type(code, type_name, "struct", false);
        let buf_name: String = GoNames.buf_name(type_name);
        let receiver: String = format!("func (b *{buf_name})");
        for (field, name) in fields.iter().zip(names) {
            self.gen_struct_setter(code, receiver.as_str(), "b.b", field, name);
        }
        self.gen_header_element_setters(code, receiver.as_str(), "b.b", (fields, names));
        self.gen_tail_element_setters(code, buf_name.as_str(), (fields, names));
        let mut_name: String = GoNames.mut_name(type_name);
        let ref_name: String = GoNames.ref_name(type_name);
        code.blank();
        code.line(
            format!(
                "// {mut_name} is a view of the encoded bytes of a [{type_name}], \
                 which sets its fixed-size fields in place."
            )
            .as_str(),
        );
        code.line(format!("type {mut_name} []byte").as_str());
        code.blank();
        code.line(
            format!("// New{mut_name} checks the bytes of a struct, and views them to set fields.")
                .as_str(),
        );
        code.open(format!("func New{mut_name}(b []byte) ({mut_name}, error) {{").as_str());
        code.check(
            format!("{ref_name}(b).Validate(protopacket.MaxLevels)").as_str(),
            "return nil, ",
        );
        code.line(format!("return {mut_name}(b), nil").as_str());
        code.close();
        code.blank();
        code.line("// Ref gets a read-only view of the bytes.");
        code.open(format!("func (m {mut_name}) Ref() {ref_name} {{").as_str());
        code.line(format!("return {ref_name}(m)").as_str());
        code.close();
        let view_name: String = GoNames.view_name(type_name);
        code.blank();
        code.line("// View gets a shared read-only view of the bytes.");
        code.open(format!("func (m {mut_name}) View() {view_name} {{").as_str());
        code.line("return m.Ref().View()");
        code.close();
        let receiver: String = format!("func (m {mut_name})");
        for (field, name) in fields.iter().zip(names) {
            if !matches!(field.layout, FieldLayout::Tail { .. }) {
                self.gen_struct_setter(code, receiver.as_str(), "m", field, name);
            }
        }
        self.gen_header_element_setters(code, receiver.as_str(), "m", (fields, names));
    }

    /// Writes the setter of the `field` with the Go `name`, of the struct of the `bytes`.
    ///
    /// # Note
    /// - A field in the header is set in place, and a field in the tail around its entry.
    fn gen_struct_setter(
        &self,
        code: &mut GoCode,
        receiver: &str,
        bytes: &str,
        field: &GoStructField<'_>,
        name: &str,
    ) {
        let field_name: &str = field.field.field_name().value();
        let param: String = self.member_type(field.field.is_boxed(), field.field.type_tag());
        code.start_fn();
        code.blank();
        code.line(format!("// Set{name} sets the field `{field_name}`.").as_str());
        code.open(format!("{receiver} Set{name}(v {param}) error {{").as_str());
        let (slot, value): (Option<Slot>, String) = self.struct_value(field, "v");
        match field.layout {
            FieldLayout::Bit { offset, bit } => {
                let value: String = match &slot {
                    Some(slot) => format!("{} && {value}", slot.present()),
                    None => value,
                };
                code.line(
                    format!("protopacket.SetBit({bytes}, {offset}, {bit}, {value})").as_str(),
                );
            }
            FieldLayout::Bytes { offset, size } => {
                code.line("e := protopacket.FieldEncoder(nil)");
                self.encode_struct_field(code, field, "v", Form::Native);
                Self::finish_value(code);
                code.line(format!("copy({bytes}[{offset}:{}], value)", offset + size).as_str());
            }
            FieldLayout::Tail { ends, count, index } => {
                code.line("e := protopacket.FieldEncoder(nil)");
                self.encode_struct_field(code, field, "v", Form::Native);
                Self::finish_value(code);
                code.line(
                    format!(
                        "set, err := protopacket.SetTail({bytes}, {ends}, {count}, {index}, value)"
                    )
                    .as_str(),
                );
                code.open("if err != nil {");
                code.line("return err");
                code.close();
                code.line(format!("{bytes} = set").as_str());
            }
        }
        if let (FieldPresence::Bit { offset, bit }, Some(slot)) = (field.presence, slot) {
            code.line(
                format!(
                    "protopacket.SetBit({bytes}, {offset}, {bit}, {})",
                    slot.present()
                )
                .as_str(),
            );
        }
        code.line("return nil");
        code.close();
    }
}

impl GoFile<'_> {
    //! Message Bufs

    /// Writes the buf of the message with the `type_name`.
    pub(super) fn gen_message_buf(
        &self,
        code: &mut GoCode,
        type_name: &str,
        fields: &[GoMessageField<'_>],
    ) {
        self.gen_buf_type(code, type_name, "message", false);
        let buf_name: String = GoNames.buf_name(type_name);
        for field in fields {
            let name: &str = field.name;
            let field_name: &str = field.field.field_name().value();
            let param: String = self.message_field_type(field, Form::Native);
            code.start_fn();
            code.blank();
            code.line(
                format!(
                    "// Set{name} sets the field `{field_name}`, or removes it when it is absent."
                )
                .as_str(),
            );
            code.open(format!("func (b *{buf_name}) Set{name}(v {param}) error {{").as_str());
            code.line("e := protopacket.FieldEncoder(nil)");
            let slot: Slot = field.slot_at(self, "v");
            code.open(format!("if {} {{", slot.present()).as_str());
            self.encode_message_value(code, field, &slot, Form::Native);
            code.close();
            Self::finish_value(code);
            code.line(
                format!(
                    "set, err := protopacket.SetField(b.b, {}, value, {})",
                    field.tag(),
                    slot.present()
                )
                .as_str(),
            );
            code.open("if err != nil {");
            code.line("return err");
            code.close();
            code.line("b.b = set");
            code.line("return nil");
            code.close();
        }
        self.gen_message_element_setters(code, buf_name.as_str(), fields);
    }
}

impl GoFile<'_> {
    //! Variant Bufs

    /// Writes the buf of the variant with the `type_name`.
    pub(super) fn gen_variant_buf(&self, code: &mut GoCode, type_name: &str, cases: &[GoCase<'_>]) {
        self.gen_buf_type(code, type_name, "variant", true);
        let buf_name: String = GoNames.buf_name(type_name);
        for case in cases {
            let suffix: String = Self::case_suffix(type_name, case);
            let case_name: &str = case.case.case_name().value();
            let case_type: &str = case.type_name.as_str();
            code.blank();
            code.line(format!("// Set{suffix} sets the case `{case_name}`.").as_str());
            let value: &str = match case.case.type_tag() {
                Some(type_tag) => {
                    let param: String = self.member_type(case.case.is_boxed(), type_tag);
                    code.open(
                        format!("func (b *{buf_name}) Set{suffix}(v {param}) error {{").as_str(),
                    );
                    "{Value: v}"
                }
                None => {
                    code.open(format!("func (b *{buf_name}) Set{suffix}() error {{").as_str());
                    "{}"
                }
            };
            code.line(
                format!("set, err := protopacket.MarshalVariant(&{case_type}{value})").as_str(),
            );
            code.open("if err != nil {");
            code.line("return err");
            code.close();
            code.line("b.b = set");
            code.line("return nil");
            code.close();
        }
    }
}
