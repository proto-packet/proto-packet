use crate::go::packet::gen_message::GoMessageField;
use crate::go::packet::gen_struct::GoStructField;
use crate::go::packet::gen_variant::GoCase;
use crate::go::{
    Dec, GO_MESSAGE_REF_METHODS, GO_STRUCT_REF_METHODS, GO_VARIANT_REF_METHODS, GoCode, GoFile,
    GoNames,
};
use crate::{FieldLayout, FieldPresence, StructLayout};
use proto_packet_tree::{TypeTag, WithCaseName, WithFieldName, WithTypeTag};

/// How the value of a nested struct, message or variant is checked.
const VALIDATE: Dec<'static> = Dec {
    fail: "return ",
    levels: "levels-1",
};

impl GoFile<'_> {
    //! Refs

    /// Writes the ref type of the `kind` of type with the `type_name`, and its constructor.
    fn gen_ref_type(&self, code: &mut GoCode, type_name: &str, kind: &str) {
        let ref_name: String = GoNames.ref_name(type_name);
        code.blank();
        code.line(
            format!(
                "// {ref_name} is a view of the encoded bytes of a [{type_name}], \
                 which reads a value when it is got."
            )
            .as_str(),
        );
        code.line("//");
        code.line("// A ref converted from bytes that weren't checked may panic when it is read.");
        code.line(format!("type {ref_name} []byte").as_str());
        code.blank();
        code.line(
            format!(
                "// New{ref_name} checks the bytes of a {kind} like its decoding, and views them."
            )
            .as_str(),
        );
        code.open(format!("func New{ref_name}(b []byte) ({ref_name}, error) {{").as_str());
        code.check(
            format!("{ref_name}(b).Validate(protopacket.MaxLevels)").as_str(),
            "return nil, ",
        );
        code.line(format!("return {ref_name}(b), nil").as_str());
        code.close();
    }

    /// Writes the start of the `Validate` method of the ref of the `kind` of type.
    fn open_validate(&self, code: &mut GoCode, ref_name: &str, kind: &str) {
        code.start_fn();
        code.blank();
        code.line(
            format!(
                "// Validate checks the bytes of the {kind} like its decoding, \
                 with the levels left for it."
            )
            .as_str(),
        );
        code.open(format!("func (r {ref_name}) Validate(levels int) error {{").as_str());
    }

    /// Writes the methods every ref has, which decode it, copy it and encode it.
    fn gen_ref_methods(&self, code: &mut GoCode, type_name: &str, kind: &str, is_variant: bool) {
        let ref_name: String = GoNames.ref_name(type_name);
        let receiver: String = format!("func (r {ref_name})");
        code.blank();
        code.line(format!("// Decode decodes the {kind}.").as_str());
        code.open(format!("{receiver} Decode() {type_name} {{").as_str());
        code.line(format!("var v {type_name}").as_str());
        if is_variant {
            code.line(
                format!("protopacket.Must(Decode{type_name}Packet(r, protopacket.MaxLevels, &v))")
                    .as_str(),
            );
        } else {
            code.line("protopacket.Must(v.DecodePacket(r, protopacket.MaxLevels))");
        }
        code.line("return v");
        code.close();
        let buf_name: String = GoNames.buf_name(type_name);
        code.blank();
        code.line("// Buf gets a buf of a copy of the bytes.");
        code.open(format!("{receiver} Buf() {buf_name} {{").as_str());
        code.line(format!("return {buf_name}{{b: protopacket.Clone(r)}}").as_str());
        code.close();
        code.blank();
        code.line("// MarshalBinary gets a copy of the bytes.");
        code.open(format!("{receiver} MarshalBinary() ([]byte, error) {{").as_str());
        code.line("return protopacket.Clone(r), nil");
        code.close();
        code.blank();
        code.line("// AppendBinary appends the bytes.");
        code.open(format!("{receiver} AppendBinary(b []byte) ([]byte, error) {{").as_str());
        code.line("return append(b, r...), nil");
        code.close();
    }
}

impl GoFile<'_> {
    //! Struct Refs

    /// Writes the ref of the struct with the `type_name`.
    pub(super) fn gen_struct_ref(
        &self,
        code: &mut GoCode,
        type_name: &str,
        (layout, fields, names): (&StructLayout, &[GoStructField<'_>], &[String]),
    ) {
        let ref_name: String = GoNames.ref_name(type_name);
        self.gen_ref_type(code, type_name, "struct");
        self.open_validate(code, ref_name.as_str(), "struct");
        code.check("protopacket.CheckLevels(levels)", "return ");
        if layout.is_fixed_size() {
            let check: String = format!("protopacket.CheckLen(r, {})", layout.size());
            code.check(check.as_str(), "return ");
        } else {
            let check: String = format!(
                "protopacket.CheckTail(r, {}, {})",
                layout.ends_offset(),
                layout.ends_count()
            );
            code.check(check.as_str(), "return ");
        }
        if let Some((last, used)) = layout.partial_bits_byte() {
            let check: String = format!("protopacket.CheckUnusedBits(r[{last}], {used})");
            code.check(check.as_str(), "return ");
        }
        for field in fields {
            self.validate_struct_field(code, field);
        }
        code.line("return nil");
        code.close();
        for (field, name) in fields.iter().zip(names) {
            self.gen_struct_getter(code, ref_name.as_str(), field, name);
        }
        self.gen_ref_methods(code, type_name, "struct", false);
    }

    /// Gets the bytes of the field in the `bytes` of its struct, and if their length is checked.
    ///
    /// # Note
    /// - A field stored as a bit has no bytes of its own.
    pub(super) fn struct_field_src(field: &GoStructField<'_>, bytes: &str) -> (String, bool) {
        match field.layout {
            FieldLayout::Bytes { offset, size } => {
                (format!("{bytes}[{offset}:{}]", offset + size), true)
            }
            FieldLayout::Bit { .. } => (String::default(), true),
            FieldLayout::Tail {
                ends,
                count: 0,
                index: _,
            } => (format!("{bytes}[{ends}:]"), false),
            FieldLayout::Tail { ends, count, index } => (
                format!(
                    "protopacket.Element({bytes}[{ends}:], {}, {index})",
                    count + 1
                ),
                false,
            ),
        }
    }

    /// Writes the check of a field of the struct of the bytes `r`, like its decoding.
    fn validate_struct_field(&self, code: &mut GoCode, field: &GoStructField<'_>) {
        if let FieldLayout::Bit { offset, bit } = field.layout {
            if let FieldPresence::Bit { offset: p, bit: q } = field.presence {
                code.open(format!("if !protopacket.GetBit(r[{p}], {q}) {{").as_str());
                let check: String = format!("protopacket.CheckAbsentBit(r[{offset}], {bit})");
                code.check(check.as_str(), "return ");
                code.close();
            }
            return;
        }
        let (src, checked): (String, bool) = Self::struct_field_src(field, "r");
        let base: &TypeTag = field.field.base_type_tag();
        match field.presence {
            FieldPresence::Required => {
                let type_tag: &TypeTag = field.field.type_tag();
                self.validate(code, type_tag, src.as_str(), VALIDATE, checked);
            }
            FieldPresence::Bit { offset, bit } => {
                let absent: &str = if checked { "CheckZeros" } else { "CheckEmpty" };
                let check: String = format!("protopacket.{absent}({src})");
                let mut value: GoCode = code.sub();
                self.validate(&mut value, base, src.as_str(), VALIDATE, checked);
                if value.is_empty() {
                    code.open(format!("if !protopacket.GetBit(r[{offset}], {bit}) {{").as_str());
                    code.check(check.as_str(), "return ");
                    code.close();
                } else {
                    code.open(format!("if protopacket.GetBit(r[{offset}], {bit}) {{").as_str());
                    code.join(value);
                    code.reopen(format!("}} else if err := {check}; err != nil {{").as_str());
                    code.line("return err");
                    code.close();
                }
            }
            FieldPresence::Zero | FieldPresence::Empty => {
                self.validate_option(code, base, src.as_str(), VALIDATE, checked);
            }
        }
    }

    /// Writes the getter of the `field` with the Go `name`.
    fn gen_struct_getter(
        &self,
        code: &mut GoCode,
        ref_name: &str,
        field: &GoStructField<'_>,
        name: &str,
    ) {
        let getter: String = GoNames.getter_name(name, GO_STRUCT_REF_METHODS);
        let type_tag: &TypeTag = field.field.type_tag();
        let base: &TypeTag = field.field.base_type_tag();
        let field_name: &str = field.field.field_name().value();
        code.start_fn();
        code.blank();
        if field.presence.is_optional() {
            code.line(
                format!("// {getter} gets the field `{field_name}`, if it is present.").as_str(),
            );
        } else {
            code.line(format!("// {getter} gets the field `{field_name}`.").as_str());
        }
        let view_type: String = self.view_type(type_tag);
        code.open(format!("func (r {ref_name}) {getter}() {view_type} {{").as_str());
        let (src, _): (String, bool) = Self::struct_field_src(field, "r");
        let value: String = match field.layout {
            FieldLayout::Bit { offset, bit } => format!("protopacket.GetBit(r[{offset}], {bit})"),
            _ => match field.presence {
                FieldPresence::Bit { .. } => self.view_expr(base, src.as_str(), 0),
                _ => self.view_expr(type_tag, src.as_str(), 0),
            },
        };
        match field.presence {
            FieldPresence::Bit { offset, bit } => {
                code.open(format!("if !protopacket.GetBit(r[{offset}], {bit}) {{").as_str());
                code.line(format!("return protopacket.None[{}]()", self.view_type(base)).as_str());
                code.close();
                code.line(format!("return protopacket.Some({value})").as_str());
            }
            _ => code.line(format!("return {value}").as_str()),
        }
        code.close();
    }
}

impl GoFile<'_> {
    //! Message Refs

    /// Writes the ref of the message with the `type_name`, of the `fields` in tag order.
    pub(super) fn gen_message_ref(
        &self,
        code: &mut GoCode,
        type_name: &str,
        fields: &[GoMessageField<'_>],
    ) {
        let ref_name: String = GoNames.ref_name(type_name);
        self.gen_ref_type(code, type_name, "message");
        self.open_validate(code, ref_name.as_str(), "message");
        code.line("m, err := protopacket.NewMessageReader(r, levels)");
        code.open("if err != nil {");
        code.line("return err");
        code.close();
        let mut cases: GoCode = code.sub();
        for field in fields {
            let mut value: GoCode = cases.sub();
            self.validate(&mut value, field.field.type_tag(), "b", VALIDATE, false);
            if !value.is_empty() {
                cases.open(format!("case {}:", field.tag()).as_str());
                cases.join(value);
                cases.end_case();
            }
        }
        code.open("for m.Next() {");
        if !cases.is_empty() {
            code.line("b := m.Value()");
            code.line("switch m.Tag() {");
            code.join(cases);
            code.line("}");
        }
        code.close();
        code.line("return m.Err()");
        code.close();
        for field in fields {
            self.gen_message_getter(code, ref_name.as_str(), field);
        }
        let tags: Vec<String> = fields
            .iter()
            .map(|field: &GoMessageField<'_>| format!(", {}", field.tag()))
            .collect();
        code.blank();
        code.line("// UnknownFields gets the fields of tags the schema doesn't have.");
        code.open(
            format!("func (r {ref_name}) UnknownFields() protopacket.UnknownFields {{").as_str(),
        );
        code.line(format!("return protopacket.ReadUnknownFields(r{})", tags.concat()).as_str());
        code.close();
        self.gen_ref_methods(code, type_name, "message", false);
    }

    /// Writes the getter of the `field`.
    fn gen_message_getter(&self, code: &mut GoCode, ref_name: &str, field: &GoMessageField<'_>) {
        let getter: String = GoNames.getter_name(field.name, GO_MESSAGE_REF_METHODS);
        let type_tag: &TypeTag = field.field.type_tag();
        let field_name: &str = field.field.field_name().value();
        code.start_fn();
        code.blank();
        code.line(format!("// {getter} gets the field `{field_name}`, if it is present.").as_str());
        let view_type: String = self.view_type(type_tag);
        code.open(
            format!("func (r {ref_name}) {getter}() protopacket.Option[{view_type}] {{").as_str(),
        );
        let read: String = self.view_fn(type_tag, 0);
        code.line(format!("return protopacket.ReadField(r, {}, {read})", field.tag()).as_str());
        code.close();
    }
}

impl GoFile<'_> {
    //! Variant Refs

    /// Writes the ref of the variant with the `type_name`.
    pub(super) fn gen_variant_ref(&self, code: &mut GoCode, type_name: &str, cases: &[GoCase<'_>]) {
        let ref_name: String = GoNames.ref_name(type_name);
        self.gen_ref_type(code, type_name, "variant");
        self.open_validate(code, ref_name.as_str(), "variant");
        let mut switch: GoCode = code.sub();
        for case in cases {
            let mut value: GoCode = switch.sub();
            match case.case.type_tag() {
                Some(type_tag) => self.validate(&mut value, type_tag, "b", VALIDATE, false),
                None => value.check("protopacket.CheckLen(b, 0)", "return "),
            }
            if !value.is_empty() {
                switch.open(format!("case {}:", case.tag()).as_str());
                switch.join(value);
                switch.end_case();
            }
        }
        if switch.is_empty() {
            code.line("_, _, err := protopacket.DecodeCase(r, levels)");
            code.line("return err");
        } else {
            code.line("tag, b, err := protopacket.DecodeCase(r, levels)");
            code.open("if err != nil {");
            code.line("return err");
            code.close();
            code.line("switch tag {");
            code.join(switch);
            code.line("}");
            code.line("return nil");
        }
        code.close();
        let receiver: String = format!("func (r {ref_name})");
        code.blank();
        code.line("// Tag gets the tag number of the case.");
        code.open(format!("{receiver} Tag() uint16 {{").as_str());
        code.line("return protopacket.DecodeUint16(r)");
        code.close();
        code.blank();
        code.line("// Value gets the bytes of the value of the case.");
        code.open(format!("{receiver} Value() []byte {{").as_str());
        code.line("return protopacket.ReadBytes(r[2:])");
        code.close();
        for case in cases {
            self.gen_case_getter(code, type_name, case);
        }
        self.gen_ref_methods(code, type_name, "variant", true);
    }

    /// Gets the name of the `case` without the variant's `type_name`. (ex: `Circle`)
    pub(super) fn case_suffix(type_name: &str, case: &GoCase<'_>) -> String {
        case.type_name
            .strip_prefix(type_name)
            .unwrap_or(case.type_name.as_str())
            .to_string()
    }

    /// Writes the getter of the `case`.
    fn gen_case_getter(&self, code: &mut GoCode, type_name: &str, case: &GoCase<'_>) {
        let ref_name: String = GoNames.ref_name(type_name);
        let suffix: String = Self::case_suffix(type_name, case);
        let getter: String = GoNames.getter_name(suffix.as_str(), GO_VARIANT_REF_METHODS);
        let case_name: &str = case.case.case_name().value();
        let tag: u16 = case.tag();
        code.start_fn();
        code.blank();
        match case.case.type_tag() {
            Some(type_tag) => {
                code.line(
                    format!(
                        "// {getter} gets the value of the case `{case_name}`, if it is the case."
                    )
                    .as_str(),
                );
                let view_type: String = self.view_type(type_tag);
                code.open(
                    format!("func (r {ref_name}) {getter}() (value {view_type}, ok bool) {{")
                        .as_str(),
                );
                code.open(format!("if r.Tag() != {tag} {{").as_str());
                code.line("return value, false");
                code.close();
                let value: String = self.view_expr(type_tag, "r[2:]", 0);
                code.line(format!("return {value}, true").as_str());
            }
            None => {
                code.line(format!("// {getter} checks if it is the case `{case_name}`.").as_str());
                code.open(format!("func (r {ref_name}) {getter}() bool {{").as_str());
                code.line(format!("return r.Tag() == {tag}").as_str());
            }
        }
        code.close();
    }
}
