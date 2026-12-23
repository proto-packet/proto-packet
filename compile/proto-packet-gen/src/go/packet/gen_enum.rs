use crate::go::packet::gen_members::{GoMember, doc_lines};
use crate::go::{GoCode, GoFile, GoNames};
use proto_packet_tree::{Enum, EnumCase, WithCaseName};

impl GoFile<'_> {
    //! Enum

    /// Writes the enum, which is a `uint16` type with a const for each case.
    ///
    /// # Note
    /// - A tag number the schema doesn't have is kept, and 0 is never a case.
    pub(crate) fn gen_enum(&self, code: &mut GoCode, enumeration: &Enum) {
        let type_name: String = GoNames.type_name(enumeration);
        let cases: Vec<(&EnumCase, String)> = enumeration
            .cases()
            .iter()
            .map(|case: &EnumCase| (case, format!("{type_name}{}", GoNames.case_name(case))))
            .collect();
        code.line(format!("type {type_name} uint16").as_str());
        if !cases.is_empty() {
            code.blank();
            code.line(format!("// The cases of {type_name}.").as_str());
            code.open("const (");
            let members: Vec<GoMember> = cases
                .iter()
                .map(|(case, name)| GoMember {
                    comments: doc_lines(*case),
                    name: name.clone(),
                    rest: format!("{type_name} = {}", case.tag_number()),
                })
                .collect();
            self.write_members(code, members.as_slice());
            code.close_with(")");
        }
        self.gen_enum_text(code, type_name.as_str(), &cases);
        self.gen_enum_json(code, type_name.as_str(), &cases);
    }

    /// Writes the `String` method and the parse fn.
    fn gen_enum_text(&self, code: &mut GoCode, type_name: &str, cases: &[(&EnumCase, String)]) {
        code.blank();
        code.line(
            "// String gets the name of the case, \
             or its tag number when the schema doesn't have it.",
        );
        code.open(format!("func (c {type_name}) String() string {{").as_str());
        if !cases.is_empty() {
            code.line("switch c {");
            for (case, name) in cases {
                code.open(format!("case {name}:").as_str());
                code.line(format!("return \"{}\"", case.case_name().value()).as_str());
                code.end_case();
            }
            code.line("}");
        }
        code.line("return protopacket.FormatTag(uint16(c))");
        code.close();
        code.blank();
        code.line(
            format!(
                "// Parse{type_name} gets the case with the name, or with the tag number as text."
            )
            .as_str(),
        );
        code.open(format!("func Parse{type_name}(text string) ({type_name}, bool) {{").as_str());
        if !cases.is_empty() {
            code.line("switch text {");
            for (case, name) in cases {
                code.open(format!("case \"{}\":", case.case_name().value()).as_str());
                code.line(format!("return {name}, true").as_str());
                code.end_case();
            }
            code.line("}");
        }
        code.line("tag, ok := protopacket.ParseTag(text)");
        code.line(format!("return {type_name}(tag), ok").as_str());
        code.close();
    }

    /// Writes the JSON methods.
    ///
    /// # Note
    /// - A case is its name, or its tag number when the schema doesn't have it.
    fn gen_enum_json(&self, code: &mut GoCode, type_name: &str, cases: &[(&EnumCase, String)]) {
        code.blank();
        code.line("// MarshalJSON writes the case as JSON.");
        code.open(format!("func (c {type_name}) MarshalJSON() ([]byte, error) {{").as_str());
        code.line("return protopacket.MarshalJSON(c)");
        code.close();
        code.blank();
        code.line("// UnmarshalJSON reads the case from JSON.");
        code.open(format!("func (c *{type_name}) UnmarshalJSON(data []byte) error {{").as_str());
        code.line("return protopacket.UnmarshalJSON(data, c)");
        code.close();
        code.blank();
        code.line("// EncodeJSON writes the case as JSON.");
        code.open(
            format!("func (c {type_name}) EncodeJSON(w *protopacket.JSONWriter) {{").as_str(),
        );
        if !cases.is_empty() {
            code.line("switch c {");
            for (case, name) in cases {
                code.open(format!("case {name}:").as_str());
                code.line(format!("w.Text(\"{}\")", case.case_name().value()).as_str());
                code.line("return");
                code.end_case();
            }
            code.line("}");
        }
        code.line("w.Enum(uint16(c))");
        code.close();
        code.blank();
        code.line("// DecodeJSON reads the case from JSON.");
        code.open(
            format!("func (c *{type_name}) DecodeJSON(r *protopacket.JSONReader) {{").as_str(),
        );
        code.line("name, tag := r.Enum()");
        if !cases.is_empty() {
            code.line("switch string(name) {");
            for (case, name) in cases {
                code.open(format!("case \"{}\":", case.case_name().value()).as_str());
                code.line(format!("tag = uint16({name})").as_str());
                code.end_case();
            }
            code.open("default:");
            code.line("tag = r.EnumTag(name, tag)");
            code.end_case();
            code.line("}");
        } else {
            code.line("tag = r.EnumTag(name, tag)");
        }
        code.line(format!("*c = {type_name}(tag)").as_str());
        code.close();
    }
}
