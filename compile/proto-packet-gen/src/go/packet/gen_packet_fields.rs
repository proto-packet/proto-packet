use crate::go::{GoCode, GoFile};

/// A field of a struct or a message, which its `PacketFields` method describes.
#[derive(Clone, Debug)]
pub(super) struct PacketField {
    /// The name in the schema.
    pub(super) schema_name: String,

    /// The tag number of a field of a message.
    pub(super) tag: Option<u16>,

    /// The Go name.
    pub(super) name: String,
}

impl GoFile<'_> {
    //! Packet Fields

    /// Writes the `PacketFields` method of a struct, or of a message with `is_message`.
    pub(super) fn gen_packet_fields(
        &self,
        code: &mut GoCode,
        type_name: &str,
        fields: &[PacketField],
        is_message: bool,
    ) {
        code.blank();
        code.line("// PacketFields gets the fields of the value, by their names and tag numbers.");
        code.open(format!("func (v *{type_name}) PacketFields() protopacket.Fields {{").as_str());
        if fields.is_empty() && !is_message {
            code.line("return protopacket.Fields{}");
            code.close();
            return;
        }
        code.open("return protopacket.Fields{");
        if !fields.is_empty() {
            code.open("Known: []protopacket.Field{");
            for field in fields {
                let tag: String = match field.tag {
                    Some(tag) => format!("Tag: {tag}, "),
                    None => String::default(),
                };
                code.line(
                    format!(
                        "{{Name: \"{}\", {tag}Pointer: &v.{}}},",
                        field.schema_name, field.name
                    )
                    .as_str(),
                );
            }
            code.close_with("},");
        }
        if is_message {
            code.line("Unknown: &v.UnknownFields,");
        }
        code.close();
        code.close();
    }
}
