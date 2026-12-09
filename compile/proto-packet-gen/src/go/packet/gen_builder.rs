use crate::StructLayout;
use crate::go::packet::gen_members::{GoMember, doc_lines};
use crate::go::packet::gen_message::GoMessageField;
use crate::go::packet::gen_struct::GoStructField;
use crate::go::packet::gen_variant::GoCase;
use crate::go::{Form, GoCode, GoFile, GoNames};
use proto_packet_tree::{TypeTag, WithCaseName, WithTypeTag};

impl GoFile<'_> {
    //! Builders

    /// Writes the doc comment of the builder of the `kind` of type with the `type_name`.
    fn builder_docs(code: &mut GoCode, type_name: &str, kind: &str) {
        let builder: String = GoNames.builder_name(type_name);
        code.blank();
        code.line(
            format!(
                "// {builder} has the fields of a [{type_name}], to encode the {kind} \
                 without making one."
            )
            .as_str(),
        );
        code.line("//");
        code.line(
            "// A list, a set or a map is elements got when it is encoded. (ex: protopacket.MapList)",
        );
    }

    /// Writes the methods that encode the builder of the `kind` with the `builder` name.
    fn gen_builder_marshal(code: &mut GoCode, builder: &str, kind: &str) {
        let receiver: String = format!("func (v *{builder})");
        code.blank();
        code.line(format!("// MarshalBinary encodes the {kind}.").as_str());
        code.open(format!("{receiver} MarshalBinary() ([]byte, error) {{").as_str());
        code.line("return protopacket.Marshal(v)");
        code.close();
        code.blank();
        code.line(
            format!("// AppendBinary appends the encoding of the {kind} to the bytes.").as_str(),
        );
        code.open(format!("{receiver} AppendBinary(b []byte) ([]byte, error) {{").as_str());
        code.line("return protopacket.AppendBinary(b, v)");
        code.close();
    }

    /// Writes the start of the fn that gets the builder of a value of the `type_name`.
    fn open_builder_of(code: &mut GoCode, type_name: &str, kind: &str) {
        let builder: String = GoNames.builder_name(type_name);
        let builder_of: String = GoNames.builder_of_name(type_name);
        code.start_fn();
        code.blank();
        code.line(
            format!("// {builder_of} gets the builder of the {kind}, which reads its fields.")
                .as_str(),
        );
        code.open(format!("func {builder_of}(v *{type_name}) {builder} {{").as_str());
        code.line(format!("var b {builder}").as_str());
    }
}

impl GoFile<'_> {
    //! Struct Builders

    /// Writes the builder of the struct with the `type_name`.
    pub(super) fn gen_struct_builder(
        &self,
        code: &mut GoCode,
        type_name: &str,
        encoded: (&StructLayout, &[GoStructField<'_>], &[String]),
    ) {
        let (_, fields, names) = encoded;
        let builder: String = GoNames.builder_name(type_name);
        Self::builder_docs(code, type_name, "struct");
        code.open(format!("type {builder} struct {{").as_str());
        let members: Vec<GoMember> = fields
            .iter()
            .zip(names)
            .map(|(field, name)| GoMember {
                comments: doc_lines(field.field),
                name: name.clone(),
                rest: self.builder_member_type(field.field.is_boxed(), field.field.type_tag()),
            })
            .collect();
        self.write_members(code, members.as_slice());
        code.close();
        Self::gen_builder_marshal(code, builder.as_str(), "struct");
        self.gen_struct_encode(code, builder.as_str(), encoded, Form::Builder);
        Self::open_builder_of(code, type_name, "struct");
        for (field, name) in fields.iter().zip(names) {
            let (is_boxed, type_tag) = (field.field.is_boxed(), field.field.type_tag());
            let place: String = format!("v.{name}");
            let value: String = self.builder_of_member(is_boxed, type_tag, place.as_str(), 0);
            code.line(format!("b.{name} = {value}").as_str());
        }
        code.line("return b");
        code.close();
    }
}

impl GoFile<'_> {
    //! Message Builders

    /// Writes the builder of the message with the `type_name`, of the `fields` in tag order.
    pub(super) fn gen_message_builder(
        &self,
        code: &mut GoCode,
        type_name: &str,
        fields: &[GoMessageField<'_>],
    ) {
        let builder: String = GoNames.builder_name(type_name);
        Self::builder_docs(code, type_name, "message");
        code.open(format!("type {builder} struct {{").as_str());
        let mut members: Vec<GoMember> = fields
            .iter()
            .map(|field: &GoMessageField<'_>| GoMember {
                comments: doc_lines(field.field),
                name: field.name.to_string(),
                rest: self.message_field_type(field, Form::Builder),
            })
            .collect();
        members.push(GoMember {
            comments: vec!["The fields of tags the schema doesn't have.".to_string()],
            name: "UnknownFields".to_string(),
            rest: "protopacket.UnknownFields".to_string(),
        });
        self.write_members(code, members.as_slice());
        code.close();
        Self::gen_builder_marshal(code, builder.as_str(), "message");
        self.gen_message_encode(code, builder.as_str(), fields, Form::Builder);
        Self::open_builder_of(code, type_name, "message");
        for field in fields {
            let name: &str = field.name;
            let value: String = self.message_field_builder(field, format!("v.{name}").as_str());
            code.line(format!("b.{name} = {value}").as_str());
        }
        code.line("b.UnknownFields = v.UnknownFields");
        code.line("return b");
        code.close();
    }

    /// Gets an expression of the builder of the `field` at the `place`.
    fn message_field_builder(&self, field: &GoMessageField<'_>, place: &str) -> String {
        let (is_boxed, type_tag) = (field.field.is_boxed(), field.field.type_tag());
        if field.is_pointer(self) {
            return self.builder_of_member(is_boxed, type_tag, place, 0);
        }
        if !self.is_built(type_tag) {
            return place.to_string();
        }
        let signature: String = format!(
            "func(e0 {}) {}",
            self.member_type(is_boxed, type_tag),
            self.builder_member_type(is_boxed, type_tag)
        );
        let value: String = self.builder_of_member(is_boxed, type_tag, "e0", 1);
        let f: String = Self::closure(signature.as_str(), value.as_str());
        format!("protopacket.MapOption({place}, {f})")
    }
}

impl GoFile<'_> {
    //! Variant Builders

    /// Writes the builder of the variant with the `type_name`.
    /// - It is an interface, with a builder of each case whose value has one.
    pub(super) fn gen_variant_builder(
        &self,
        code: &mut GoCode,
        type_name: &str,
        cases: &[GoCase<'_>],
    ) {
        let builder: String = GoNames.builder_name(type_name);
        code.blank();
        code.line(
            format!(
                "// {builder} is a case of a [{type_name}] or its builder, \
                 to encode the variant without making one."
            )
            .as_str(),
        );
        code.open(format!("type {builder} interface {{").as_str());
        code.line("protopacket.Encodable");
        code.line(format!("is{type_name}()").as_str());
        code.close();
        let built: Vec<(&GoCase<'_>, &TypeTag)> = cases
            .iter()
            .filter_map(|case: &GoCase<'_>| {
                case.case
                    .type_tag()
                    .filter(|type_tag: &&TypeTag| self.is_built(type_tag))
                    .map(|type_tag: &TypeTag| (case, type_tag))
            })
            .collect();
        for (case, type_tag) in &built {
            self.gen_case_builder(code, type_name, case, type_tag);
        }
        let builder_of: String = GoNames.builder_of_name(type_name);
        code.start_fn();
        code.blank();
        code.line(
            format!("// {builder_of} gets the builder of the case, which reads its value.")
                .as_str(),
        );
        code.open(format!("func {builder_of}(v {type_name}) {builder} {{").as_str());
        code.line("switch c := v.(type) {");
        for (case, type_tag) in &built {
            let case_builder: String = GoNames.builder_name(case.type_name.as_str());
            let value: String =
                self.builder_of_member(case.case.is_boxed(), type_tag, "c.Value", 0);
            code.open(format!("case *{}:", case.type_name).as_str());
            code.line(format!("return &{case_builder}{{Value: {value}}}").as_str());
            code.end_case();
        }
        code.line("}");
        code.line("return v");
        code.close();
    }

    /// Writes the builder of the `case` of the value of the `type_tag`.
    fn gen_case_builder(
        &self,
        code: &mut GoCode,
        type_name: &str,
        case: &GoCase<'_>,
        type_tag: &TypeTag,
    ) {
        let case_builder: String = GoNames.builder_name(case.type_name.as_str());
        let is_boxed: bool = case.case.is_boxed();
        code.blank();
        code.line(
            format!(
                "// {case_builder} is the builder of the case `{}` of [{type_name}].",
                case.case.case_name().value()
            )
            .as_str(),
        );
        code.open(format!("type {case_builder} struct {{").as_str());
        code.line(format!("Value {}", self.builder_member_type(is_boxed, type_tag)).as_str());
        code.close();
        code.blank();
        code.line(format!("func (*{case_builder}) is{type_name}() {{}}").as_str());
        Self::gen_builder_marshal(code, case_builder.as_str(), "variant");
        code.start_fn();
        code.blank();
        code.line("// EncodePacket writes the case.");
        code.open(
            format!("func (v *{case_builder}) EncodePacket(e *protopacket.Encoder) {{").as_str(),
        );
        code.open(format!("if start, ok := e.Case({}); ok {{", case.tag()).as_str());
        self.encode_member_form(Form::Builder, code, is_boxed, type_tag, "v.Value");
        code.line("e.EndCase(start)");
        code.close();
        code.close();
    }
}
