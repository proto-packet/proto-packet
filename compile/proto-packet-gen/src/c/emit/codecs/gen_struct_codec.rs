use super::CBody;
use crate::c::{CContext, CGenerator, CMember, COptional, CTypeDec};
use crate::{FieldLayout, FieldPresence, StructLayout};
use proto_packet_tree::TypeDec;

impl CGenerator {
    //! Struct Codecs

    /// Gets the bodies of the codec of the struct of the `type_dec`.
    pub(super) fn struct_codec(
        &self,
        context: &CContext<'_>,
        type_dec: &CTypeDec<'_>,
    ) -> [CBody; 3] {
        let TypeDec::Struct(structure) = type_dec.type_dec else {
            return Default::default();
        };
        let name: &str = context.type_dec_name(type_dec);
        let layout: StructLayout = StructLayout::new(context.layout(), structure);
        let members: Vec<CMember<'_>> = context.members(type_dec.type_dec);
        let fields: Vec<(COptional, FieldLayout, FieldPresence)> = members
            .iter()
            .zip(layout.fields().iter().zip(layout.presences()))
            .filter_map(
                |(member, (field, presence)): (&CMember<'_>, (&FieldLayout, &FieldPresence))| {
                    let place: String = format!("value->{}", member.member);
                    let value: COptional = COptional::new(&place, member.c_type.as_ref()?);
                    Some((value, *field, *presence))
                },
            )
            .collect();
        [
            Self::struct_measure(context, name, &layout, &fields),
            Self::struct_write(context, name, &layout, &fields),
            Self::struct_read(context, name, &layout, &fields),
        ]
    }

    /// Gets the body of the function that measures the struct with the C `name`.
    fn struct_measure(
        context: &CContext<'_>,
        name: &str,
        layout: &StructLayout,
        fields: &[(COptional, FieldLayout, FieldPresence)],
    ) -> CBody {
        let mut body: CBody = CBody::of_measure(name);
        let mut checks: CBody = CBody::default();
        for (value, field, presence) in fields {
            let len: Option<&str> = match field {
                FieldLayout::Tail { .. } => Some("size"),
                _ => None,
            };
            let lines: Vec<String> = value.value.measure(context, len);
            if lines.is_empty() {
                continue;
            }
            if presence.is_optional() {
                checks.add_if(&value.presence, lines);
            } else {
                checks.add_lines(lines);
            }
        }
        if checks.contains("&checked") {
            body.add_line("size_t checked = 0;");
        }
        if layout.is_fixed_size() {
            body.append(checks);
            body.add_line(format!("*len += {};", layout.size()));
            body.add_line("return PP_OK;");
        } else {
            body.add_line(format!("size_t size = {};", layout.size()));
            body.append(checks);
            body.add_line("return pp_check_size(size, len);");
        }
        body
    }

    /// Gets the body of the function that writes the struct with the C `name`.
    fn struct_write(
        context: &CContext<'_>,
        name: &str,
        layout: &StructLayout,
        fields: &[(COptional, FieldLayout, FieldPresence)],
    ) -> CBody {
        let mut body: CBody = CBody::of_write(name);
        if layout.size() > 0 {
            body.add_line(format!("memset(p, 0, {});", layout.size()));
        }
        if !layout.is_fixed_size() {
            body.add_line(format!(
                "uint8_t *ends = {};",
                Self::at("p", layout.ends_offset())
            ));
            body.add_line(format!("uint8_t *q = {};", Self::at("p", layout.size())));
        }
        for (value, field, presence) in fields {
            body.append(Self::struct_field_write(context, value, *field, *presence));
        }
        if layout.is_fixed_size() {
            body.add_line(format!("return {};", Self::at("p", layout.size())));
        } else {
            body.add_line("return q;");
        }
        body
    }

    /// Gets the statements that write a field of a struct.
    ///
    /// # Note
    /// - The end of a tail field is written even when it is absent, since its end is still there.
    fn struct_field_write(
        context: &CContext<'_>,
        value: &COptional,
        field: FieldLayout,
        presence: FieldPresence,
    ) -> CBody {
        let mut body: CBody = CBody::default();
        let mut lines: Vec<String> = Vec::default();
        if let FieldPresence::Bit { offset, bit } = presence {
            lines.push(format!("pp_put_bit(p, {offset}, {bit}, true);"));
        }
        let mut end: Option<String> = None;
        match field {
            FieldLayout::Bytes { offset, .. } => {
                let to: String = Self::at("p", offset);
                lines.push(format!("{};", value.value.put(context, &to)));
            }
            FieldLayout::Bit { offset, bit } => {
                let bit_value: String = value.value.itself();
                lines.push(format!("pp_put_bit(p, {offset}, {bit}, {bit_value});"));
            }
            FieldLayout::Tail { count, index, .. } => {
                lines.push(format!("q = {};", value.value.put(context, "q")));
                if index < count {
                    end = Some(format!("pp_put_end(ends, {index}, {}, q);", count + 1));
                }
            }
        }
        if presence.is_optional() {
            body.add_if(&value.presence, lines);
        } else {
            body.add_lines(lines);
        }
        body.add_lines(end);
        body
    }

    /// Gets the body of the function that reads the struct with the C `name`.
    ///
    /// # Note
    /// - The bytes are checked in the order the runtime checks them, so the errors are the same.
    fn struct_read(
        context: &CContext<'_>,
        name: &str,
        layout: &StructLayout,
        fields: &[(COptional, FieldLayout, FieldPresence)],
    ) -> CBody {
        let mut body: CBody = CBody::of_read(name);
        if layout.size() > 0 {
            let condition: String = format!("n < {}", layout.size());
            body.add_fail(condition, "PP_ERROR_TOO_SHORT");
        }
        if let Some((offset, used)) = layout.partial_bits_byte() {
            let condition: String = format!("(p[{offset}] >> {used}) != 0");
            body.add_fail(condition, "PP_ERROR_INVALID_BIT_PADDING");
        }
        if !layout.is_fixed_size() {
            let ends: usize = layout.ends_offset();
            body.add_line(format!("const uint8_t *ends = {};", Self::at("p", ends)));
            body.add_line(format!("size_t ends_len = n - {ends};"));
            if layout.ends_count() > 0 {
                let first: usize = layout.size() - ends;
                let check: String = format!(
                    "PP_TRY(pp_check_ends(ends, ends_len, {}, {first}));",
                    layout.ends_count()
                );
                body.add_line(check);
            }
            body.add_line("pp_bytes entry;");
        }
        for (value, field, presence) in fields {
            body.append(Self::struct_field_read(
                context, layout, value, *field, *presence,
            ));
        }
        body.add_line("return PP_OK;");
        body
    }

    /// Gets the statements that read a field of the struct of the `layout`.
    fn struct_field_read(
        context: &CContext<'_>,
        layout: &StructLayout,
        value: &COptional,
        field: FieldLayout,
        presence: FieldPresence,
    ) -> CBody {
        let mut body: CBody = CBody::default();
        let mut present: Vec<String> = value.mark.iter().cloned().collect();
        let (bytes, absent): (Vec<String>, String) = match field {
            FieldLayout::Bytes { offset, size } => {
                let p: String = Self::at("p", offset);
                let lines: Vec<String> = value.value.load(context, &p, &size.to_string(), true);
                (lines, format!("PP_TRY(pp_check_absent({p}, {size}));"))
            }
            FieldLayout::Bit { offset, bit } => {
                let read: String = format!("pp_read_bit(p, {offset}, {bit})");
                let lines: Vec<String> = vec![format!("{} = {read};", value.value.itself())];
                (lines, format!("if ({read}) {{"))
            }
            FieldLayout::Tail { index, .. } => {
                let first: usize = layout.size() - layout.ends_offset();
                let count: usize = layout.ends_count() + 1;
                let entry: String =
                    format!("entry = pp_entry_at(ends, ends_len, {count}, {first}, {index});");
                body.add_line(entry);
                let lines: Vec<String> =
                    value.value.load(context, "entry.data", "entry.len", false);
                (lines, "if (entry.len != 0) {".to_string())
            }
        };
        present.extend(bytes);
        match presence {
            FieldPresence::Required => {
                body.add_lines(present);
            }
            FieldPresence::Bit { offset, bit } => {
                let condition: String = format!("pp_read_bit(p, {offset}, {bit})");
                body.add_if(condition, present);
                body.add_absent(&absent);
            }
            FieldPresence::Zero => {
                let FieldLayout::Bytes { offset, .. } = field else {
                    return body;
                };
                let condition: String = format!("pp_read_u16({}) != 0", Self::at("p", offset));
                body.add_if(condition, present);
            }
            FieldPresence::Empty => {
                body.add_if("entry.len != 0", present);
            }
        }
        body
    }
}
