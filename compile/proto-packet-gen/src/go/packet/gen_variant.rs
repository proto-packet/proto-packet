use crate::escape;
use crate::go::packet::gen_members::doc_lines;
use crate::go::{Dec, GoCode, GoFile, GoNames};
use proto_packet_tree::{Variant, VariantCase, WithCaseName};

/// A case of a variant, with the name of its Go type.
#[derive(Clone, Debug)]
pub(super) struct GoCase<'a> {
    pub(super) case: &'a VariantCase,
    pub(super) type_name: String,
}

impl GoCase<'_> {
    //! Properties

    /// Gets the tag number.
    pub(super) fn tag(&self) -> u16 {
        self.case.tag_number().get()
    }

    /// Gets the schema name.
    pub(super) fn name(&self) -> &str {
        self.case.case_name().value()
    }
}

impl GoFile<'_> {
    //! Variant

    /// Gets the name of the Go type of the `case` of the variant with the `type_name`.
    ///
    /// # Note
    /// - A case named like the case of an unrecognized tag gets a trailing `_`.
    /// - So does a case named like a form of the variant. (ex: `Ref` for `ShapeRef`)
    pub(crate) fn case_type_name(type_name: &str, case: &VariantCase) -> String {
        let name: String = GoNames.case_name(case);
        let case_type: String = format!("{type_name}{name}");
        let is_reserved: bool = name == GoNames::UNRECOGNIZED
            || GoNames.form_names(type_name, false).contains(&case_type);
        escape(case_type.as_str(), is_reserved)
    }

    /// Writes the variant: an interface, & a struct for each case that implements it.
    pub(crate) fn gen_variant(&self, code: &mut GoCode, variant: &Variant) {
        let type_name: String = GoNames.type_name(variant);
        let cases: Vec<GoCase<'_>> = variant
            .cases()
            .iter()
            .map(|case: &VariantCase| GoCase {
                case,
                type_name: Self::case_type_name(type_name.as_str(), case),
            })
            .collect();
        let unrecognized: String = format!("{type_name}{}", GoNames::UNRECOGNIZED);
        code.open(format!("type {type_name} interface {{").as_str());
        code.line("protopacket.Variant");
        code.line(format!("is{type_name}()").as_str());
        code.close();
        for case in &cases {
            self.gen_case(code, type_name.as_str(), case);
        }
        self.gen_unrecognized_case(code, type_name.as_str(), unrecognized.as_str());
        self.gen_variant_unmarshal(code, type_name.as_str());
        self.gen_variant_decode(code, type_name.as_str(), &cases, unrecognized.as_str());
        self.gen_variant_decode_json(code, type_name.as_str(), &cases);
        self.gen_variant_forms(code, variant, type_name.as_str(), &cases);
    }

    /// Writes the type of a case & its methods.
    fn gen_case(&self, code: &mut GoCode, type_name: &str, case: &GoCase<'_>) {
        let case_type: &str = case.type_name.as_str();
        code.blank();
        let docs: Vec<String> = doc_lines(case.case);
        code.comments(docs.as_slice());
        if !docs.is_empty() {
            code.line("//");
        }
        code.line(
            format!(
                "// {case_type} is the case `{}` of [{type_name}].",
                case.name()
            )
            .as_str(),
        );
        match case.case.type_tag() {
            Some(type_tag) => {
                code.open(format!("type {case_type} struct {{").as_str());
                code.line(
                    format!("Value {}", self.member_type(case.case.is_boxed(), type_tag)).as_str(),
                );
                code.close();
            }
            None => code.line(format!("type {case_type} struct{{}}").as_str()),
        }
        self.gen_case_methods(code, type_name, case_type);
        code.start_fn();
        code.blank();
        code.line("// EncodePacket writes the case.");
        code.open(
            format!("func (v *{case_type}) EncodePacket(e *protopacket.Encoder) {{").as_str(),
        );
        code.open(format!("if start, ok := e.Case({}); ok {{", case.tag()).as_str());
        if let Some(type_tag) = case.case.type_tag() {
            self.encode_member(code, case.case.is_boxed(), type_tag, "v.Value");
        }
        code.line("e.EndCase(start)");
        code.close();
        code.close();
        code.start_fn();
        code.blank();
        code.line("// EncodeJSON writes the case as JSON.");
        code.open(
            format!("func (v *{case_type}) EncodeJSON(w *protopacket.JSONWriter) {{").as_str(),
        );
        self.enter(code, "w");
        match case.case.type_tag() {
            Some(type_tag) => {
                code.line("w.ObjectStart()");
                code.line(format!("w.Key(\"{}\")", case.name()).as_str());
                self.write_json_member(code, case.case.is_boxed(), type_tag, "v.Value");
                code.line("w.ObjectEnd()");
            }
            None => code.line(format!("w.Text(\"{}\")", case.name()).as_str()),
        }
        code.line("w.Exit()");
        code.close();
    }

    /// Writes the methods every case has.
    fn gen_case_methods(&self, code: &mut GoCode, type_name: &str, case_type: &str) {
        code.blank();
        code.line(format!("func (*{case_type}) is{type_name}() {{}}").as_str());
        let receiver: String = format!("func (v *{case_type})");
        code.blank();
        code.line("// MarshalBinary encodes the variant.");
        code.open(format!("{receiver} MarshalBinary() ([]byte, error) {{").as_str());
        code.line("return protopacket.Marshal(v)");
        code.close();
        code.blank();
        code.line("// AppendBinary appends the encoding of the variant to the bytes.");
        code.open(format!("{receiver} AppendBinary(b []byte) ([]byte, error) {{").as_str());
        code.line("return protopacket.AppendBinary(b, v)");
        code.close();
        self.gen_json_methods(code, receiver.as_str(), "variant");
    }

    /// Writes the case of a tag number the schema doesn't have.
    fn gen_unrecognized_case(&self, code: &mut GoCode, type_name: &str, case_type: &str) {
        code.blank();
        code.line(
            format!(
                "// {case_type} is a case of [{type_name}] \
                 with a tag number the schema doesn't have."
            )
            .as_str(),
        );
        code.open(format!("type {case_type} struct {{").as_str());
        code.line("Tag   uint16");
        code.line("Value []byte");
        code.close();
        self.gen_case_methods(code, type_name, case_type);
        code.blank();
        code.line("// EncodePacket writes the case, with its value as it is.");
        code.open(
            format!("func (v *{case_type}) EncodePacket(e *protopacket.Encoder) {{").as_str(),
        );
        code.line("e.Unrecognized(v.Tag, v.Value)");
        code.close();
        code.blank();
        code.line("// EncodeJSON writes the case as JSON, with its value as base-64 by its tag.");
        code.open(
            format!("func (v *{case_type}) EncodeJSON(w *protopacket.JSONWriter) {{").as_str(),
        );
        code.line("w.Unrecognized(v.Tag, v.Value)");
        code.close();
    }

    /// Writes the fns that decode a variant from binary & from JSON.
    fn gen_variant_unmarshal(&self, code: &mut GoCode, type_name: &str) {
        code.blank();
        code.line(
            format!("// Unmarshal{type_name} decodes the variant from its exact bytes.").as_str(),
        );
        code.open(
            format!("func Unmarshal{type_name}(data []byte) ({type_name}, error) {{").as_str(),
        );
        code.line(format!("var v {type_name}").as_str());
        code.line(
            format!("err := Decode{type_name}Packet(data, protopacket.MaxLevels, &v)").as_str(),
        );
        code.line("return v, err");
        code.close();
        code.blank();
        code.line(format!("// Unmarshal{type_name}JSON reads the variant from JSON.").as_str());
        code.open(
            format!("func Unmarshal{type_name}JSON(data []byte) ({type_name}, error) {{").as_str(),
        );
        code.line(format!("var v {type_name}").as_str());
        code.line("r := protopacket.NewJSONReader(data)");
        code.line(format!("Decode{type_name}JSON(&r, &v)").as_str());
        code.line("return v, r.Finish()");
        code.close();
    }

    /// Writes the fns that decode a variant from its bytes.
    fn gen_variant_decode(
        &self,
        code: &mut GoCode,
        type_name: &str,
        cases: &[GoCase<'_>],
        unrecognized: &str,
    ) {
        code.blank();
        code.line(
            format!(
                "// Decode{type_name}Packet reads the variant from its exact bytes, \
                 with the levels left for it."
            )
            .as_str(),
        );
        code.open(
            format!(
                "func Decode{type_name}Packet(b []byte, levels int, dst *{type_name}) error {{"
            )
            .as_str(),
        );
        code.line("tag, value, err := protopacket.DecodeCase(b, levels)");
        code.open("if err != nil {");
        code.line("return err");
        code.close();
        code.line(format!("return decode{type_name}Case(tag, value, levels-1, dst)").as_str());
        code.close();
        code.start_fn();
        code.blank();
        code.line(
            "// decode{type_name}Case decodes the value of the case with the tag."
                .replace("{type_name}", type_name)
                .as_str(),
        );
        code.open(
            format!(
                "func decode{type_name}Case(tag uint16, b []byte, levels int, \
                 dst *{type_name}) error {{"
            )
            .as_str(),
        );
        let dec: Dec<'_> = Dec {
            fail: "return ",
            levels: "levels",
        };
        let unknown: String =
            format!("*dst = &{unrecognized}{{Tag: tag, Value: protopacket.DecodeBytes(b)}}");
        if cases.is_empty() {
            code.line(unknown.as_str());
            code.line("return nil");
            code.close();
            return;
        }
        code.line("switch tag {");
        for case in cases {
            code.open(format!("case {}:", case.tag()).as_str());
            match case.case.type_tag() {
                Some(type_tag) => {
                    code.line(format!("c := &{}{{}}", case.type_name).as_str());
                    self.decode_member(code, case.case.is_boxed(), type_tag, "b", "c.Value", dec);
                    code.line("*dst = c");
                }
                None => {
                    code.check("protopacket.CheckLen(b, 0)", "return ");
                    code.line(format!("*dst = &{}{{}}", case.type_name).as_str());
                }
            }
            code.end_case();
        }
        code.open("default:");
        code.line(unknown.as_str());
        code.end_case();
        code.line("}");
        code.line("return nil");
        code.close();
    }

    /// Writes the fn that reads a variant from JSON.
    ///
    /// # Note
    /// - A case is an object of its name & its value, or the name of a case without a value.
    /// - A case can also be read as base-64 bytes by its tag. (ex: `{"1": "AQ=="}`)
    fn gen_variant_decode_json(&self, code: &mut GoCode, type_name: &str, cases: &[GoCase<'_>]) {
        code.start_fn();
        code.blank();
        code.line(format!("// Decode{type_name}JSON reads the variant from JSON.").as_str());
        code.open(
            format!("func Decode{type_name}JSON(r *protopacket.JSONReader, dst *{type_name}) {{")
                .as_str(),
        );
        self.enter(code, "r");
        code.line("name, value := r.Variant()");
        if !cases.is_empty() {
            code.line("switch string(name) {");
        }
        for case in cases {
            code.open(format!("case \"{}\":", case.name()).as_str());
            match case.case.type_tag() {
                Some(type_tag) => {
                    code.open("if r.CaseValue(value) {");
                    code.line(format!("c := &{}{{}}", case.type_name).as_str());
                    self.read_json_member(code, case.case.is_boxed(), type_tag, "c.Value");
                    code.line("*dst = c");
                    code.close();
                }
                None => {
                    code.line("r.EmptyCase(value)");
                    code.line(format!("*dst = &{}{{}}", case.type_name).as_str());
                }
            }
            code.end_case();
        }
        if !cases.is_empty() {
            code.open("default:");
        }
        code.open("if tag, ok := protopacket.ParseTag(name); ok && r.CaseValue(value) {");
        code.line(
            format!("r.FailWith(decode{type_name}Case(tag, r.Bytes(), r.Levels(), dst))").as_str(),
        );
        code.reopen("} else {");
        code.line("r.UnknownCase(name)");
        code.close();
        if !cases.is_empty() {
            code.end_case();
            code.line("}");
        }
        code.open("if value {");
        code.line("r.VariantEnd()");
        code.close();
        code.line("r.Exit()");
        code.close();
    }
}
