use crate::c::{CContext, CGenerator, CMember, COptional, CType, CTypeDec, CValue};
use crate::{FieldLayout, FieldPresence, StructLayout, message_tag_order, variant_tag_order};
use proto_packet_tree::TypeDec;

/// The statements of the body of a function, each with the levels it is in from the body.
type CBody = Vec<(usize, String)>;

/// A message field paired with its tag number.
type CMessageField = (u16, COptional);

/// A function of a codec.
struct CCodecFunction {
    /// The C type of the result.
    returns: &'static str,

    /// The suffix of the name, after the C name of the type and a `_`.
    suffix: &'static str,

    /// The parameters.
    params: &'static [&'static str],
}

impl CGenerator {
    //! Constants

    /// The functions of a codec, in the order of the `pp_codec`.
    const CODEC_FUNCTIONS: [CCodecFunction; 3] = [
        CCodecFunction {
            returns: "pp_error",
            suffix: "measure",
            params: &["const void *data", "int levels", "size_t *len"],
        },
        CCodecFunction {
            returns: "uint8_t *",
            suffix: "write",
            params: &["const void *data", "uint8_t *p"],
        },
        CCodecFunction {
            returns: "pp_error",
            suffix: "read",
            params: &[
                "const uint8_t *p",
                "size_t n",
                "pp_arena *arena",
                "int levels",
                "void *data",
            ],
        },
    ];

    /// The size of the count of the high tags and the tag bits of a message.
    const MESSAGE_HEADER_SIZE: usize = 10;

    /// The most tag number of a message field whose presence is a bit of the header.
    const MESSAGE_BIT_TAGS: u16 = 64;
}

impl CGenerator {
    //! Codecs
    //!
    //! A codec measures, writes and reads a struct, a message or a variant in straight lines.
    //! The runtime calls it through the `pp_type` of the type.

    /// Checks if the `type_dec` has a codec.
    pub(crate) fn has_codec(type_dec: &CTypeDec<'_>) -> bool {
        matches!(
            type_dec.type_dec,
            TypeDec::Struct(_) | TypeDec::Message(_) | TypeDec::Variant(_)
        )
    }

    /// Writes the declarations of the functions of the codecs, so each can call any other.
    pub(crate) fn write_codec_decs(&self, context: &CContext<'_>, code: &mut String) {
        for type_dec in context.type_decs() {
            if Self::has_codec(type_dec) {
                let name: &str = context.type_dec_name(type_dec);
                code.push('\n');
                for function in &Self::CODEC_FUNCTIONS {
                    self.write_codec_head(name, function, ");", code);
                }
            }
        }
    }

    /// Writes the head of the codec `function` of the type with the C `name`, and the `end`.
    fn write_codec_head(
        &self,
        name: &str,
        function: &CCodecFunction,
        end: &str,
        code: &mut String,
    ) {
        let space: &str = if function.returns.ends_with('*') {
            ""
        } else {
            " "
        };
        let head: String = format!(
            "static {}{space}{name}_{}(",
            function.returns, function.suffix
        );
        let params: Vec<String> = function
            .params
            .iter()
            .map(|param: &&str| param.to_string())
            .collect();
        self.write_list(code, 0, head.as_str(), &params, end, false);
    }

    /// Writes the functions and the `pp_codec` of the codec of the `type_dec`, if it has one.
    pub(crate) fn write_codec(
        &self,
        context: &CContext<'_>,
        type_dec: &CTypeDec<'_>,
        code: &mut String,
    ) {
        if !Self::has_codec(type_dec) {
            return;
        }
        let name: &str = context.type_dec_name(type_dec);
        let bodies: [CBody; 3] = match type_dec.type_dec {
            TypeDec::Struct(_) => self.struct_codec(context, type_dec),
            TypeDec::Message(_) => self.message_codec(context, type_dec),
            _ => self.variant_codec(context, type_dec),
        };
        for (function, body) in Self::CODEC_FUNCTIONS.iter().zip(bodies) {
            code.push('\n');
            self.write_codec_head(name, function, ") {", code);
            for (level, statement) in Self::with_unused(function, Self::without_unused(body)) {
                self.write_statement(code, level + 1, statement.as_str());
            }
            code.push_str("}\n");
        }
        code.push('\n');
        let items: Vec<String> = Self::CODEC_FUNCTIONS
            .iter()
            .map(|function: &CCodecFunction| format!("{name}_{}", function.suffix))
            .collect();
        let head: String = format!("static const pp_codec {name}_codec = {{");
        self.write_list(code, 0, head.as_str(), &items, "};", true);
    }

    /// Gets the `body` of the `function`, with a `(void)` first for each parameter it doesn't use.
    fn with_unused(function: &CCodecFunction, body: CBody) -> CBody {
        let mut unused: CBody = Vec::default();
        for param in function.params {
            let name: &str = param.rsplit([' ', '*']).next().unwrap_or_default();
            let is_used: bool = body
                .iter()
                .any(|(_, statement): &(usize, String)| Self::uses(statement, name));
            if !is_used {
                unused.push((0, format!("(void){name};")));
            }
        }
        unused.extend(body);
        unused
    }

    /// Gets the `body` without the declarations of the variables it doesn't use.
    ///
    /// # Note
    /// - A variable is only used by a declaration of another variable that is used.
    fn without_unused(mut body: CBody) -> CBody {
        let mut index: usize = body.len();
        while index > 0 {
            index -= 1;
            let Some(name) = Self::declared(&body[index]) else {
                continue;
            };
            let is_used: bool = body.iter().enumerate().any(
                |(other, (_, statement)): (usize, &(usize, String))| {
                    other != index && Self::uses(statement, name.as_str())
                },
            );
            if !is_used {
                body.remove(index);
                index = body.len();
            }
        }
        body
    }

    /// Gets the name of the variable the `line` declares, if it declares one.
    ///
    /// # Note
    /// - A declaration is a type and a name, like `const T *name`, then a `;` or a ` = `.
    fn declared((level, statement): &(usize, String)) -> Option<String> {
        if *level != 0 || statement.starts_with("return ") {
            return None;
        }
        let head: &str = match statement.split_once(" = ") {
            Some((head, _)) => head,
            None => statement.strip_suffix(';')?,
        };
        let is_declaration: bool = head.contains(' ')
            && head
                .chars()
                .all(|c: char| c.is_ascii_alphanumeric() || matches!(c, '_' | ' ' | '*'));
        if !is_declaration {
            return None;
        }
        head.rsplit([' ', '*']).next().map(str::to_string)
    }

    /// Checks if the `statement` uses the C name `name`.
    fn uses(statement: &str, name: &str) -> bool {
        let is_name = |c: char| c.is_ascii_alphanumeric() || c == '_';
        statement
            .match_indices(name)
            .any(|(index, _): (usize, &str)| {
                let before: Option<char> = statement[..index].chars().next_back();
                let after: Option<char> = statement[index + name.len()..].chars().next();
                !before.is_some_and(is_name) && !after.is_some_and(is_name)
            })
    }

    /// Pushes the block of the `head` and the `inner` statements to the `body`, at the `level`.
    fn push_block(body: &mut CBody, level: usize, head: String, inner: Vec<String>) {
        body.push((level, format!("{head} {{")));
        body.extend(inner.into_iter().map(|line: String| (level + 1, line)));
        body.push((level, "}".to_string()));
    }

    /// Pushes the `return` of the `error` when the `condition` is true to the `body`.
    fn push_fail(body: &mut CBody, condition: &str, error: &str) {
        Self::push_block(
            body,
            0,
            format!("if ({condition})"),
            vec![format!("return {error};")],
        );
    }

    /// Gets the first statements of a function that reads into a value of the C `name`.
    ///
    /// # Note
    /// - With no value to read into, it reads into a value on the stack.
    fn read_start(name: &str) -> CBody {
        vec![
            (0, format!("{name} scratch;")),
            (
                0,
                format!("{name} *value = data != NULL ? data : &scratch;"),
            ),
            (0, "if (levels <= 0) {".to_string()),
            (1, "return PP_ERROR_NESTED_TOO_DEEP;".to_string()),
            (0, "}".to_string()),
        ]
    }

    /// Gets the first statements of a function that measures a value of the C `name`.
    fn measure_start(name: &str) -> CBody {
        vec![
            (0, format!("const {name} *value = data;")),
            (0, "if (levels <= 0) {".to_string()),
            (1, "return PP_ERROR_NESTED_TOO_DEEP;".to_string()),
            (0, "}".to_string()),
        ]
    }

    /// Gets the C expression of the `offset` from the `p`.
    fn at(p: &str, offset: usize) -> String {
        if offset == 0 {
            p.to_string()
        } else {
            format!("{p} + {offset}")
        }
    }
}

impl CGenerator {
    //! Struct Codecs

    /// Gets the bodies of the codec of the struct of the `type_dec`.
    fn struct_codec(&self, context: &CContext<'_>, type_dec: &CTypeDec<'_>) -> [CBody; 3] {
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
        let mut body: CBody = Self::measure_start(name);
        let mut checks: CBody = Vec::default();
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
                Self::push_block(&mut checks, 0, format!("if ({})", value.presence), lines);
            } else {
                checks.extend(lines.into_iter().map(|line: String| (0, line)));
            }
        }
        if checks
            .iter()
            .any(|(_, line): &(usize, String)| line.contains("&checked"))
        {
            body.push((0, "size_t checked = 0;".to_string()));
        }
        if layout.is_fixed_size() {
            body.extend(checks);
            body.push((0, format!("*len += {};", layout.size())));
            body.push((0, "return PP_OK;".to_string()));
        } else {
            body.push((0, format!("size_t size = {};", layout.size())));
            body.extend(checks);
            body.push((0, "return pp_check_size(size, len);".to_string()));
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
        let mut body: CBody = vec![(0, format!("const {name} *value = data;"))];
        if layout.size() > 0 {
            body.push((0, format!("memset(p, 0, {});", layout.size())));
        }
        if !layout.is_fixed_size() {
            body.push((
                0,
                format!("uint8_t *ends = {};", Self::at("p", layout.ends_offset())),
            ));
            body.push((0, format!("uint8_t *q = {};", Self::at("p", layout.size()))));
        }
        for (value, field, presence) in fields {
            body.extend(Self::struct_field_write(context, value, *field, *presence));
        }
        if layout.is_fixed_size() {
            body.push((0, format!("return {};", Self::at("p", layout.size()))));
        } else {
            body.push((0, "return q;".to_string()));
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
        let mut body: CBody = Vec::default();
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
            Self::push_block(&mut body, 0, format!("if ({})", value.presence), lines);
        } else {
            body.extend(lines.into_iter().map(|line: String| (0, line)));
        }
        body.extend(end.map(|end: String| (0, end)));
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
        let mut body: CBody = Self::read_start(name);
        if layout.size() > 0 {
            let condition: String = format!("n < {}", layout.size());
            Self::push_fail(&mut body, &condition, "PP_ERROR_TOO_SHORT");
        }
        if let Some((offset, used)) = layout.partial_bits_byte() {
            let condition: String = format!("(p[{offset}] >> {used}) != 0");
            Self::push_fail(&mut body, &condition, "PP_ERROR_INVALID_BIT_PADDING");
        }
        if !layout.is_fixed_size() {
            let ends: usize = layout.ends_offset();
            body.push((0, format!("const uint8_t *ends = {};", Self::at("p", ends))));
            body.push((0, format!("size_t ends_len = n - {ends};")));
            if layout.ends_count() > 0 {
                let first: usize = layout.size() - ends;
                let check: String = format!(
                    "PP_TRY(pp_check_ends(ends, ends_len, {}, {first}));",
                    layout.ends_count()
                );
                body.push((0, check));
            }
            body.push((0, "pp_bytes entry;".to_string()));
        }
        for (value, field, presence) in fields {
            body.extend(Self::struct_field_read(
                context, layout, value, *field, *presence,
            ));
        }
        body.push((0, "return PP_OK;".to_string()));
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
        let mut body: CBody = Vec::default();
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
                body.push((0, entry));
                let lines: Vec<String> =
                    value.value.load(context, "entry.data", "entry.len", false);
                (lines, "if (entry.len != 0) {".to_string())
            }
        };
        present.extend(bytes);
        match presence {
            FieldPresence::Required => {
                body.extend(present.into_iter().map(|line: String| (0, line)));
            }
            FieldPresence::Bit { offset, bit } => {
                let head: String = format!("if (pp_read_bit(p, {offset}, {bit}))");
                Self::push_block(&mut body, 0, head, present);
                Self::push_absent(&mut body, &absent);
            }
            FieldPresence::Zero => {
                let FieldLayout::Bytes { offset, .. } = field else {
                    return body;
                };
                let head: String = format!("if (pp_read_u16({}) != 0)", Self::at("p", offset));
                Self::push_block(&mut body, 0, head, present);
            }
            FieldPresence::Empty => {
                Self::push_block(&mut body, 0, "if (entry.len != 0)".to_string(), present);
            }
        }
        body
    }

    /// Pushes the check of an absent field to the `body`, after the block of its presence.
    ///
    /// # Note
    /// - The `absent` check is a statement, or the head of an `if` whose bytes fail the field.
    fn push_absent(body: &mut CBody, absent: &str) {
        body.pop();
        match absent.strip_suffix(" {") {
            Some(condition) => {
                body.push((0, format!("}} else {condition} {{")));
                body.push((1, "return PP_ERROR_INVALID_OPTIONAL;".to_string()));
            }
            None => {
                body.push((0, "} else {".to_string()));
                body.push((1, absent.to_string()));
            }
        }
        body.push((0, "}".to_string()));
    }
}

impl CGenerator {
    //! Message Codecs

    /// Gets the bodies of the codec of the message of the `type_dec`.
    fn message_codec(&self, context: &CContext<'_>, type_dec: &CTypeDec<'_>) -> [CBody; 3] {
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
        let mut body: CBody = Self::measure_start(name);
        Self::push_block(
            &mut body,
            0,
            "if (value->unknown_fields.len > 0)".to_string(),
            vec![format!(
                "return pp_walk_measure(&{name}_type, value, levels, len);"
            )],
        );
        let (low_fields, high_fields): (&[CMessageField], &[CMessageField]) =
            Self::split_message_fields(fields);
        if high_fields.is_empty() {
            body.push((0, "size_t count = 0;".to_string()));
            body.push((0, "size_t size = 0;".to_string()));
            for (_, value) in fields {
                let mut lines: Vec<String> = value.value.measure(context, Some("size"));
                lines.push("count++;".to_string());
                Self::push_block(&mut body, 0, format!("if ({})", value.presence), lines);
            }
            body.push((0, "return pp_check_message(count, size, len);".to_string()));
            return body;
        }
        if !low_fields.is_empty() {
            body.push((0, "size_t count = 0;".to_string()));
        }
        body.push((0, "size_t high = 0;".to_string()));
        body.push((0, "size_t size = 0;".to_string()));
        for (_, value) in low_fields {
            let mut lines: Vec<String> = value.value.measure(context, Some("size"));
            lines.push("count++;".to_string());
            Self::push_block(&mut body, 0, format!("if ({})", value.presence), lines);
        }
        for (_, value) in high_fields {
            let mut lines: Vec<String> = value.value.measure(context, Some("size"));
            lines.push("high++;".to_string());
            Self::push_block(&mut body, 0, format!("if ({})", value.presence), lines);
        }
        let total: &str = if low_fields.is_empty() {
            "high"
        } else {
            "count + high"
        };
        body.push((
            0,
            format!("return pp_check_message_tags({total}, high, size, len);"),
        ));
        body
    }

    /// Gets the body of the function that writes the message with the C `name`.
    fn message_write(context: &CContext<'_>, name: &str, fields: &[CMessageField]) -> CBody {
        let mut body: CBody = vec![(0, format!("const {name} *value = data;"))];
        Self::push_block(
            &mut body,
            0,
            "if (value->unknown_fields.len > 0)".to_string(),
            vec![format!("return pp_walk_write(&{name}_type, value, p);")],
        );
        let (low_fields, high_fields): (&[CMessageField], &[CMessageField]) =
            Self::split_message_fields(fields);
        if high_fields.is_empty() {
            body.push((0, "uint64_t bits = 0;".to_string()));
            for (tag, value) in fields {
                body.push((0, format!("bits |= pp_tag_bit({tag}, {});", value.presence)));
            }
            Self::push_fail(&mut body, "bits == 0", "p");
            body.push((0, "size_t count = pp_count_bits(bits);".to_string()));
            body.push((
                0,
                "uint8_t *ends = pp_put_u64(pp_put_u16(p, 0), bits);".to_string(),
            ));
            body.push((
                0,
                "uint8_t *q = ends + PP_END_SIZE * (count - 1);".to_string(),
            ));
        } else {
            if !low_fields.is_empty() {
                body.push((0, "uint64_t bits = 0;".to_string()));
                for (tag, value) in low_fields {
                    body.push((0, format!("bits |= pp_tag_bit({tag}, {});", value.presence)));
                }
            }
            body.push((0, "size_t high = 0;".to_string()));
            for (_, value) in high_fields {
                Self::push_block(
                    &mut body,
                    0,
                    format!("if ({})", value.presence),
                    vec!["high++;".to_string()],
                );
            }
            let count_expr: &str = if low_fields.is_empty() {
                "high"
            } else {
                "pp_count_bits(bits) + high"
            };
            body.push((0, format!("size_t count = {count_expr};")));
            Self::push_fail(&mut body, "count == 0", "p");
            let bits_expr: &str = if low_fields.is_empty() { "0" } else { "bits" };
            body.push((
                0,
                format!("uint8_t *q = pp_put_u64(pp_put_u16(p, (uint16_t)high), {bits_expr});"),
            ));
            for (tag, value) in high_fields {
                Self::push_block(
                    &mut body,
                    0,
                    format!("if ({})", value.presence),
                    vec![format!("q = pp_put_u16(q, {tag});")],
                );
            }
            body.push((0, "uint8_t *ends = q;".to_string()));
            body.push((0, "q = ends + PP_END_SIZE * (count - 1);".to_string()));
        }
        if fields.len() > 1 {
            body.push((0, "size_t index = 0;".to_string()));
        }
        for (position, (_, value)) in fields.iter().enumerate() {
            let mut lines: Vec<String> = vec![format!("q = {};", value.value.put(context, "q"))];
            if position + 1 < fields.len() {
                lines.push("pp_put_end(ends, index++, count, q);".to_string());
            }
            Self::push_block(&mut body, 0, format!("if ({})", value.presence), lines);
        }
        body.push((0, "return q;".to_string()));
        body
    }

    /// Gets the body of the function that reads the message with the C `name`.
    ///
    /// # Note
    /// - A message with a field its type doesn't know is read by the runtime, which keeps it.
    /// - The bytes are checked in the order the runtime checks them, so the errors are the same.
    fn message_read(context: &CContext<'_>, name: &str, fields: &[CMessageField]) -> CBody {
        let mut body: CBody = Self::read_start(name);
        let (low_fields, high_fields): (&[CMessageField], &[CMessageField]) =
            Self::split_message_fields(fields);
        if high_fields.is_empty() {
            body.extend(Self::message_header_read(name, fields));
        } else {
            body.extend(Self::message_header_read_high(
                name,
                low_fields,
                high_fields,
            ));
        }
        if fields.len() > 1 {
            body.push((0, "size_t index = 0;".to_string()));
        }
        body.push((0, "pp_bytes entry;".to_string()));
        for (position, (tag, value)) in low_fields.iter().enumerate() {
            let index: &str = Self::message_entry_index(fields.len(), position);
            let lines: Vec<String> = Self::message_field_read(context, value, index, false);
            Self::push_block(&mut body, 0, format!("if (pp_has_tag(bits, {tag}))"), lines);
        }
        if high_fields.len() > 1 {
            body.push((0, "hi = 0;".to_string()));
        }
        for (high_pos, (tag, value)) in high_fields.iter().enumerate() {
            let position: usize = low_fields.len() + high_pos;
            let index: &str = Self::message_entry_index(fields.len(), position);
            let is_last_high: bool = high_pos + 1 == high_fields.len();
            let advance_hi: bool = high_fields.len() > 1 && !is_last_high;
            let lines: Vec<String> = Self::message_field_read(context, value, index, advance_hi);
            if high_fields.len() == 1 && low_fields.is_empty() {
                body.extend(lines.into_iter().map(|line: String| (0, line)));
            } else if high_fields.len() == 1 {
                Self::push_block(&mut body, 0, "if (high > 0)".to_string(), lines);
            } else if !is_last_high {
                let head: String = format!("if (hi < high && pp_read_u16(tags + 2 * hi) == {tag})");
                Self::push_block(&mut body, 0, head, lines);
            } else {
                Self::push_block(&mut body, 0, "if (hi < high)".to_string(), lines);
            }
        }
        body.push((0, "return PP_OK;".to_string()));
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
        let mut body: CBody = Vec::default();
        Self::push_fail(&mut body, "n == 0", "PP_OK");
        let header: usize = Self::MESSAGE_HEADER_SIZE;
        Self::push_fail(&mut body, &format!("n < {header}"), "PP_ERROR_TOO_SHORT");
        body.push((0, "size_t high = pp_read_u16(p);".to_string()));
        let high_len: usize = high_fields.len();
        let walk: String = format!("return pp_walk_read(&{name}_type, p, n, arena, levels, data);");
        if low_fields.is_empty() {
            let unknown: String = format!("high > {high_len} || pp_read_u64(p + 2) != 0");
            Self::push_block(&mut body, 0, format!("if ({unknown})"), vec![walk.clone()]);
            body.push((0, "size_t count = high;".to_string()));
        } else {
            body.push((0, "uint64_t bits = pp_read_u64(p + 2);".to_string()));
            let known: u64 = low_fields
                .iter()
                .fold(0, |known: u64, (tag, _): &(u16, COptional)| {
                    known | 1 << (tag - 1)
                });
            let unknown: String = if known == u64::MAX {
                format!("high > {high_len}")
            } else {
                format!("high > {high_len} || (bits & ~(uint64_t)0x{known:X}) != 0")
            };
            Self::push_block(&mut body, 0, format!("if ({unknown})"), vec![walk.clone()]);
            body.push((0, "size_t count = pp_count_bits(bits) + high;".to_string()));
        }
        Self::push_fail(&mut body, "count == 0", "PP_ERROR_INVALID_MESSAGE");
        body.push((0, format!("size_t ends_offset = {header} + 2 * high;")));
        body.push((0, "size_t first = PP_END_SIZE * (count - 1);".to_string()));
        Self::push_fail(&mut body, "n < ends_offset + first", "PP_ERROR_TOO_SHORT");
        if high_len == 1 {
            let tag: u16 = high_fields[0].0;
            let mismatch: String = if low_fields.is_empty() {
                format!("pp_read_u16(p + {header}) != {tag}")
            } else {
                format!("high > 0 && pp_read_u16(p + {header}) != {tag}")
            };
            Self::push_block(&mut body, 0, format!("if ({mismatch})"), vec![walk]);
        } else {
            body.push((0, format!("const uint8_t *tags = p + {header};")));
            body.push((0, "size_t hi = 0;".to_string()));
            for (tag, _) in high_fields {
                let head: String = format!("if (hi < high && pp_read_u16(tags + 2 * hi) == {tag})");
                Self::push_block(&mut body, 0, head, vec!["hi++;".to_string()]);
            }
            Self::push_block(&mut body, 0, "if (hi != high)".to_string(), vec![walk]);
        }
        body.push((0, "const uint8_t *ends = p + ends_offset;".to_string()));
        body.push((0, "size_t ends_len = n - ends_offset;".to_string()));
        let check: &str = "PP_TRY(pp_check_ends(ends, ends_len, count - 1, first));";
        body.push((0, check.to_string()));
        body
    }

    /// Gets the statements that check the header of the message with the C `name` and the `fields`.
    ///
    /// # Note
    /// - A message with a tag past the `fields` is read by the runtime.
    fn message_header_read(name: &str, fields: &[CMessageField]) -> CBody {
        let mut body: CBody = Vec::default();
        Self::push_fail(&mut body, "n == 0", "PP_OK");
        let header: usize = Self::MESSAGE_HEADER_SIZE;
        Self::push_fail(&mut body, &format!("n < {header}"), "PP_ERROR_TOO_SHORT");
        body.push((0, "uint64_t bits = pp_read_u64(p + 2);".to_string()));
        let known: u64 = fields
            .iter()
            .fold(0, |known: u64, (tag, _): &(u16, COptional)| {
                known | 1 << (tag - 1)
            });
        let unknown: String = if known == u64::MAX {
            "pp_read_u16(p) != 0".to_string()
        } else {
            format!("pp_read_u16(p) != 0 || (bits & ~(uint64_t)0x{known:X}) != 0")
        };
        let walk: String = format!("return pp_walk_read(&{name}_type, p, n, arena, levels, data);");
        Self::push_block(&mut body, 0, format!("if ({unknown})"), vec![walk]);
        body.push((0, "size_t count = pp_count_bits(bits);".to_string()));
        Self::push_fail(&mut body, "count == 0", "PP_ERROR_INVALID_MESSAGE");
        body.push((0, format!("const uint8_t *ends = p + {header};")));
        body.push((0, format!("size_t ends_len = n - {header};")));
        body.push((0, "size_t first = PP_END_SIZE * (count - 1);".to_string()));
        Self::push_fail(&mut body, "ends_len < first", "PP_ERROR_TOO_SHORT");
        let check: &str = "PP_TRY(pp_check_ends(ends, ends_len, count - 1, first));";
        body.push((0, check.to_string()));
        body
    }
}

impl CGenerator {
    //! Variant Codecs

    /// Gets the bodies of the codec of the variant of the `type_dec`.
    fn variant_codec(&self, context: &CContext<'_>, type_dec: &CTypeDec<'_>) -> [CBody; 3] {
        let TypeDec::Variant(variant) = type_dec.type_dec else {
            return Default::default();
        };
        let name: &str = context.type_dec_name(type_dec);
        let members: Vec<CMember<'_>> = context.members(type_dec.type_dec);
        let cases: Vec<(String, Option<CValue>)> = variant_tag_order(variant)
            .iter()
            .map(|index: &usize| {
                let member: &CMember<'_> = &members[*index];
                let place: String = format!("value->{}", member.member);
                let value: Option<CValue> = member
                    .c_type
                    .as_ref()
                    .map(|c_type: &CType| CValue::of_member(place, c_type));
                (member.constant.clone(), value)
            })
            .collect();
        [
            Self::variant_measure(context, name, &cases),
            Self::variant_write(context, name, &cases),
            Self::variant_read(context, name, &cases),
        ]
    }

    /// Gets the body of the function that measures the variant with the C `name`.
    fn variant_measure(
        context: &CContext<'_>,
        name: &str,
        cases: &[(String, Option<CValue>)],
    ) -> CBody {
        let mut body: CBody = Self::measure_start(name);
        body.push((0, "size_t size = 2;".to_string()));
        let mut arms: Vec<(String, Vec<String>)> = vec![(
            "0".to_string(),
            vec!["return PP_ERROR_INVALID_VARIANT;".to_string()],
        )];
        for (constant, value) in cases {
            let mut lines: Vec<String> = value
                .as_ref()
                .map(|value: &CValue| value.measure(context, Some("size")))
                .unwrap_or_default();
            lines.push("break;".to_string());
            arms.push((constant.clone(), lines));
        }
        let default: Vec<String> = vec![
            "PP_TRY(pp_check_unknown(value->unknown, &size));".to_string(),
            "break;".to_string(),
        ];
        Self::push_switch(&mut body, "value->tag", arms, default);
        body.push((0, "return pp_check_size(size, len);".to_string()));
        body
    }

    /// Gets the body of the function that writes the variant with the C `name`.
    fn variant_write(
        context: &CContext<'_>,
        name: &str,
        cases: &[(String, Option<CValue>)],
    ) -> CBody {
        let mut body: CBody = vec![
            (0, format!("const {name} *value = data;")),
            (0, "uint8_t *q = pp_put_u16(p, value->tag);".to_string()),
        ];
        let arms: Vec<(String, Vec<String>)> = cases
            .iter()
            .map(|(constant, value): &(String, Option<CValue>)| {
                let end: String = match value {
                    Some(value) => value.put(context, "q"),
                    None => "q".to_string(),
                };
                (constant.clone(), vec![format!("return {end};")])
            })
            .collect();
        let default: Vec<String> = vec!["return pp_put_unknown(q, value->unknown);".to_string()];
        Self::push_switch(&mut body, "value->tag", arms, default);
        body
    }

    /// Gets the body of the function that reads the variant with the C `name`.
    ///
    /// # Note
    /// - The bytes are checked in the order the runtime checks them, so the errors are the same.
    fn variant_read(
        context: &CContext<'_>,
        name: &str,
        cases: &[(String, Option<CValue>)],
    ) -> CBody {
        let mut body: CBody = Self::read_start(name);
        Self::push_fail(&mut body, "n < 2", "PP_ERROR_TOO_SHORT");
        body.push((0, "value->tag = pp_read_u16(p);".to_string()));
        let mut arms: Vec<(String, Vec<String>)> = vec![(
            "0".to_string(),
            vec!["return PP_ERROR_INVALID_VARIANT;".to_string()],
        )];
        for (constant, value) in cases {
            let lines: Vec<String> = match value {
                Some(value) => {
                    let mut lines: Vec<String> = value.load(context, "p + 2", "n - 2", false);
                    lines.push("return PP_OK;".to_string());
                    lines
                }
                None => vec!["return pp_check_len(n, 2);".to_string()],
            };
            arms.push((constant.clone(), lines));
        }
        let default: Vec<String> =
            vec!["return pp_load_unknown(p + 2, n - 2, arena, &value->unknown);".to_string()];
        Self::push_switch(&mut body, "value->tag", arms, default);
        body
    }

    /// Pushes the `switch` of the `value` to the `body`, with its `arms` and its `default`.
    ///
    /// # Note
    /// - The arms with the same statements share them, so no two arms are the same.
    fn push_switch(
        body: &mut CBody,
        value: &str,
        arms: Vec<(String, Vec<String>)>,
        default: Vec<String>,
    ) {
        let mut groups: Vec<(Vec<String>, Vec<String>)> = Vec::default();
        for (label, lines) in arms {
            match groups
                .iter_mut()
                .find(|(_, group): &&mut (Vec<String>, Vec<String>)| *group == lines)
            {
                Some((labels, _)) => labels.push(label),
                None => groups.push((vec![label], lines)),
            }
        }
        body.push((0, format!("switch ({value}) {{")));
        for (labels, lines) in groups {
            for label in labels {
                body.push((1, format!("case {label}:")));
            }
            body.extend(lines.into_iter().map(|line: String| (2, line)));
        }
        body.push((1, "default:".to_string()));
        body.extend(default.into_iter().map(|line: String| (2, line)));
        body.push((0, "}".to_string()));
    }
}
