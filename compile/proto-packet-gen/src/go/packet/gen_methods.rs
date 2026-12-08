use crate::Docs;
use crate::go::packet::gen_members::DEPRECATED;
use crate::go::{GoCode, GoFile};
use proto_packet_tree::TypeDec;

impl GoFile<'_> {
    //! Methods

    /// Writes the methods of a struct or a message of the `type_name` that the runtime implements.
    pub(crate) fn gen_marshal_methods(&self, code: &mut GoCode, type_name: &str, kind: &str) {
        let receiver: String = format!("func (v *{type_name})");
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
        code.blank();
        code.line(format!("// UnmarshalBinary decodes the {kind} from its exact bytes.").as_str());
        code.open(format!("{receiver} UnmarshalBinary(data []byte) error {{").as_str());
        code.line("return protopacket.Unmarshal(data, v)");
        code.close();
        self.gen_json_methods(code, receiver.as_str(), kind);
        code.blank();
        code.line(format!("// UnmarshalJSON reads the {kind} from JSON.").as_str());
        code.open(format!("{receiver} UnmarshalJSON(data []byte) error {{").as_str());
        code.line("return protopacket.UnmarshalJSON(data, v)");
        code.close();
    }

    /// Writes the `MarshalJSON` method of the `receiver`.
    pub(crate) fn gen_json_methods(&self, code: &mut GoCode, receiver: &str, kind: &str) {
        code.blank();
        code.line(format!("// MarshalJSON writes the {kind} as JSON.").as_str());
        code.open(format!("{receiver} MarshalJSON() ([]byte, error) {{").as_str());
        code.line("return protopacket.MarshalJSON(v)");
        code.close();
    }

    /// Writes the start of a fn that enters a level of the `writer`, which is `e`, `w` or `r`.
    pub(crate) fn enter(&self, code: &mut GoCode, writer: &str) {
        code.open(format!("if !{writer}.Enter() {{").as_str());
        code.line("return");
        code.close();
    }

    /// Writes the doc comment of the `type_dec`: its prose & its schema text as code.
    pub(crate) fn gen_type_docs(&self, code: &mut GoCode, type_dec: &TypeDec) {
        let docs: Docs = Docs::of_type(type_dec);
        let prose: Vec<String> = docs.prose(DEPRECATED);
        code.comments(prose.as_slice());
        if !prose.is_empty() {
            code.line("//");
        }
        code.schema_docs(docs.schema().unwrap_or_default());
    }
}
