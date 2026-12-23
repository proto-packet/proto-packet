use super::CBody;
use crate::c::{CContext, CGenerator, CMember, COptional, CTypeDec};
use crate::message_tag_order;
use proto_packet_tree::TypeDec;

/// A message field paired with its tag number.
type CMessageField = (u16, COptional);

impl CGenerator {
    //! Constants

    /// The size of the count of the high tags and the tag bits of a message.
    const MESSAGE_HEADER_SIZE: usize = 10;

    /// The most tag number of a message field whose presence is a bit of the header.
    const MESSAGE_BIT_TAGS: u16 = 64;
}

impl CGenerator {
    //! Message Codecs

    /// Gets the bodies of the codec of the message of the `type_dec`.
    pub(super) fn message_codec(
        &self,
        context: &CContext<'_>,
        type_dec: &CTypeDec<'_>,
    ) -> [CBody; 3] {
        let TypeDec::Message(message) = type_dec.type_dec else {
            return Default::default();
        };
        let name: &str = context.type_dec_name(type_dec);
        let members: Vec<CMember<'_>> = context.members(type_dec.type_dec);
        let fields: Vec<CMessageField> = message_tag_order(message)
            .iter()
            .filter_map(|index: &usize| {
                let member: &CMember<'_> = &members[*index];
                let place: String = format!("value->{}", member.member);
                let value: COptional = COptional::new(&place, member.c_type.as_ref()?);
                Some((member.tag, value))
            })
            .collect();
        [
            Self::message_measure(context, name, &fields),
            Self::message_write(context, name, &fields),
            Self::message_read(context, name, &fields),
        ]
    }

    /// Splits message `fields` in tag order into tags up to 64 and tags past 64.
    fn split_message_fields(fields: &[CMessageField]) -> (&[CMessageField], &[CMessageField]) {
        let split: usize =
            fields.partition_point(|(tag, _): &CMessageField| *tag <= Self::MESSAGE_BIT_TAGS);
        fields.split_at(split)
    }

    /// Gets the body of the function that measures the message with the C `name`.
    ///
    /// # Note
    /// - A message with unknown fields is measured by the runtime, which keeps them in tag order.
    fn message_measure(context: &CContext<'_>, name: &str, fields: &[CMessageField]) -> CBody {
        let mut body: CBody = CBody::of_measure(name);
        body.add_if(
            "value->unknown_fields.len > 0",
            vec![format!(
                "return pp_walk_measure(&{name}_type, value, levels, len);"
            )],
        );
        let (low_fields, high_fields): (&[CMessageField], &[CMessageField]) =
            Self::split_message_fields(fields);
        if high_fields.is_empty() {
            body.add_line("size_t count = 0;");
            body.add_line("size_t size = 0;");
            for (_, value) in fields {
                let mut lines: Vec<String> = value.value.measure(context, Some("size"));
                lines.push("count++;".to_string());
                body.add_if(&value.presence, lines);
            }
            body.add_line("return pp_check_message(count, size, len);");
            return body;
        }
        if !low_fields.is_empty() {
            body.add_line("size_t count = 0;");
        }
        body.add_line("size_t high = 0;");
        body.add_line("size_t size = 0;");
        for (_, value) in low_fields {
            let mut lines: Vec<String> = value.value.measure(context, Some("size"));
            lines.push("count++;".to_string());
            body.add_if(&value.presence, lines);
        }
        for (_, value) in high_fields {
            let mut lines: Vec<String> = value.value.measure(context, Some("size"));
            lines.push("high++;".to_string());
            body.add_if(&value.presence, lines);
        }
        let total: &str = if low_fields.is_empty() {
            "high"
        } else {
            "count + high"
        };
        body.add_line(format!(
            "return pp_check_message_tags({total}, high, size, len);"
        ));
        body
    }

    /// Gets the body of the function that writes the message with the C `name`.
    fn message_write(context: &CContext<'_>, name: &str, fields: &[CMessageField]) -> CBody {
        let mut body: CBody = CBody::of_write(name);
        body.add_if(
            "value->unknown_fields.len > 0",
            vec![format!("return pp_walk_write(&{name}_type, value, p);")],
        );
        let (low_fields, high_fields): (&[CMessageField], &[CMessageField]) =
            Self::split_message_fields(fields);
        if high_fields.is_empty() {
            body.add_line("uint64_t bits = 0;");
            for (tag, value) in fields {
                body.add_line(format!("bits |= pp_tag_bit({tag}, {});", value.presence));
            }
            body.add_fail("bits == 0", "p");
            body.add_line("size_t count = pp_count_bits(bits);");
            body.add_line("uint8_t *ends = pp_put_u64(pp_put_u16(p, 0), bits);");
            body.add_line("uint8_t *q = ends + PP_END_SIZE * (count - 1);");
        } else {
            if !low_fields.is_empty() {
                body.add_line("uint64_t bits = 0;");
                for (tag, value) in low_fields {
                    body.add_line(format!("bits |= pp_tag_bit({tag}, {});", value.presence));
                }
            }
            body.add_line("size_t high = 0;");
            for (_, value) in high_fields {
                body.add_if(&value.presence, vec!["high++;".to_string()]);
            }
            let count_expr: &str = if low_fields.is_empty() {
                "high"
            } else {
                "pp_count_bits(bits) + high"
            };
            body.add_line(format!("size_t count = {count_expr};"));
            body.add_fail("count == 0", "p");
            let bits_expr: &str = if low_fields.is_empty() { "0" } else { "bits" };
            body.add_line(format!(
                "uint8_t *q = pp_put_u64(pp_put_u16(p, (uint16_t)high), {bits_expr});"
            ));
            for (tag, value) in high_fields {
                body.add_if(&value.presence, vec![format!("q = pp_put_u16(q, {tag});")]);
            }
            body.add_line("uint8_t *ends = q;");
            body.add_line("q = ends + PP_END_SIZE * (count - 1);");
        }
        if fields.len() > 1 {
            body.add_line("size_t index = 0;");
        }
        for (position, (_, value)) in fields.iter().enumerate() {
            let mut lines: Vec<String> = vec![format!("q = {};", value.value.put(context, "q"))];
            if position + 1 < fields.len() {
                lines.push("pp_put_end(ends, index++, count, q);".to_string());
            }
            body.add_if(&value.presence, lines);
        }
        body.add_line("return q;");
        body
    }

    /// Gets the body of the function that reads the message with the C `name`.
    ///
    /// # Note
    /// - A message with a field its type doesn't know is read by the runtime, which keeps it.
    /// - The bytes are checked in the order the runtime checks them, so the errors are the same.
    fn message_read(context: &CContext<'_>, name: &str, fields: &[CMessageField]) -> CBody {
        let mut body: CBody = CBody::of_read(name);
        let (low_fields, high_fields): (&[CMessageField], &[CMessageField]) =
            Self::split_message_fields(fields);
        if high_fields.is_empty() {
            body.append(Self::message_header_read(name, fields));
        } else {
            body.append(Self::message_header_read_high(
                name,
                low_fields,
                high_fields,
            ));
        }
        if fields.len() > 1 {
            body.add_line("size_t index = 0;");
        }
        body.add_line("pp_bytes entry;");
        for (position, (tag, value)) in low_fields.iter().enumerate() {
            let index: &str = Self::message_entry_index(fields.len(), position);
            let lines: Vec<String> = Self::message_field_read(context, value, index, false);
            body.add_if(format!("pp_has_tag(bits, {tag})"), lines);
        }
        if high_fields.len() > 1 {
            body.add_line("hi = 0;");
        }
        for (high_pos, (tag, value)) in high_fields.iter().enumerate() {
            let position: usize = low_fields.len() + high_pos;
            let index: &str = Self::message_entry_index(fields.len(), position);
            let is_last_high: bool = high_pos + 1 == high_fields.len();
            let advance_hi: bool = high_fields.len() > 1 && !is_last_high;
            let lines: Vec<String> = Self::message_field_read(context, value, index, advance_hi);
            if high_fields.len() == 1 && low_fields.is_empty() {
                body.add_lines(lines);
            } else if high_fields.len() == 1 {
                body.add_if("high > 0", lines);
            } else if !is_last_high {
                let condition: String = format!("hi < high && pp_read_u16(tags + 2 * hi) == {tag}");
                body.add_if(condition, lines);
            } else {
                body.add_if("hi < high", lines);
            }
        }
        body.add_line("return PP_OK;");
        body
    }

    /// Gets the index expression for a message entry at `position` out of `total` fields.
    fn message_entry_index(total: usize, position: usize) -> &'static str {
        if total == 1 {
            "0"
        } else if position + 1 < total {
            "index++"
        } else {
            "index"
        }
    }

    /// Gets the statements that read one present message field from its entry.
    fn message_field_read(
        context: &CContext<'_>,
        value: &COptional,
        index: &str,
        advance_hi: bool,
    ) -> Vec<String> {
        let mut lines: Vec<String> = Vec::default();
        if advance_hi {
            lines.push("hi++;".to_string());
        }
        lines.push(format!(
            "entry = pp_entry_at(ends, ends_len, count, first, {index});"
        ));
        lines.extend(value.mark.iter().cloned());
        lines.extend(value.value.load(context, "entry.data", "entry.len", false));
        lines
    }

    /// Gets the statements that check the header of a message with high tags.
    fn message_header_read_high(
        name: &str,
        low_fields: &[CMessageField],
        high_fields: &[CMessageField],
    ) -> CBody {
        let mut body: CBody = CBody::default();
        body.add_fail("n == 0", "PP_OK");
        let header: usize = Self::MESSAGE_HEADER_SIZE;
        body.add_fail(format!("n < {header}"), "PP_ERROR_TOO_SHORT");
        body.add_line("size_t high = pp_read_u16(p);");
        let high_len: usize = high_fields.len();
        let walk: String = format!("return pp_walk_read(&{name}_type, p, n, arena, levels, data);");
        if low_fields.is_empty() {
            let unknown: String = format!("high > {high_len} || pp_read_u64(p + 2) != 0");
            body.add_if(unknown, vec![walk.clone()]);
            body.add_line("size_t count = high;");
        } else {
            body.add_line("uint64_t bits = pp_read_u64(p + 2);");
            let known: u64 = Self::known_bits(low_fields);
            let unknown: String = if known == u64::MAX {
                format!("high > {high_len}")
            } else {
                format!("high > {high_len} || (bits & ~(uint64_t)0x{known:X}) != 0")
            };
            body.add_if(unknown, vec![walk.clone()]);
            body.add_line("size_t count = pp_count_bits(bits) + high;");
        }
        body.add_fail("count == 0", "PP_ERROR_INVALID_MESSAGE");
        body.add_line(format!("size_t ends_offset = {header} + 2 * high;"));
        body.add_line("size_t first = PP_END_SIZE * (count - 1);");
        body.add_fail("n < ends_offset + first", "PP_ERROR_TOO_SHORT");
        if high_len == 1 {
            let tag: u16 = high_fields[0].0;
            let mismatch: String = if low_fields.is_empty() {
                format!("pp_read_u16(p + {header}) != {tag}")
            } else {
                format!("high > 0 && pp_read_u16(p + {header}) != {tag}")
            };
            body.add_if(mismatch, vec![walk]);
        } else {
            body.add_line(format!("const uint8_t *tags = p + {header};"));
            body.add_line("size_t hi = 0;");
            for (tag, _) in high_fields {
                let condition: String = format!("hi < high && pp_read_u16(tags + 2 * hi) == {tag}");
                body.add_if(condition, vec!["hi++;".to_string()]);
            }
            body.add_if("hi != high", vec![walk]);
        }
        body.add_line("const uint8_t *ends = p + ends_offset;");
        body.add_line("size_t ends_len = n - ends_offset;");
        let check: &str = "PP_TRY(pp_check_ends(ends, ends_len, count - 1, first));";
        body.add_line(check);
        body
    }

    /// Gets the statements that check the header of the message with the C `name` and the `fields`.
    ///
    /// # Note
    /// - A message with a tag past the `fields` is read by the runtime.
    fn message_header_read(name: &str, fields: &[CMessageField]) -> CBody {
        let mut body: CBody = CBody::default();
        body.add_fail("n == 0", "PP_OK");
        let header: usize = Self::MESSAGE_HEADER_SIZE;
        body.add_fail(format!("n < {header}"), "PP_ERROR_TOO_SHORT");
        body.add_line("uint64_t bits = pp_read_u64(p + 2);");
        let known: u64 = Self::known_bits(fields);
        let unknown: String = if known == u64::MAX {
            "pp_read_u16(p) != 0".to_string()
        } else {
            format!("pp_read_u16(p) != 0 || (bits & ~(uint64_t)0x{known:X}) != 0")
        };
        let walk: String = format!("return pp_walk_read(&{name}_type, p, n, arena, levels, data);");
        body.add_if(unknown, vec![walk]);
        body.add_line("size_t count = pp_count_bits(bits);");
        body.add_fail("count == 0", "PP_ERROR_INVALID_MESSAGE");
        body.add_line(format!("const uint8_t *ends = p + {header};"));
        body.add_line(format!("size_t ends_len = n - {header};"));
        body.add_line("size_t first = PP_END_SIZE * (count - 1);");
        body.add_fail("ends_len < first", "PP_ERROR_TOO_SHORT");
        let check: &str = "PP_TRY(pp_check_ends(ends, ends_len, count - 1, first));";
        body.add_line(check);
        body
    }

    /// Gets the tag bits of the `fields`, whose tags are bits of the header.
    fn known_bits(fields: &[CMessageField]) -> u64 {
        fields
            .iter()
            .fold(0, |known: u64, (tag, _): &CMessageField| {
                known | 1 << (tag - 1)
            })
    }
}
