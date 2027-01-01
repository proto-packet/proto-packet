use crate::typescript::{FileContext, ScriptCode, ScriptExpr};
use crate::{Docs, FieldLayout, FieldPresence, StructBit, StructLayout};
use proto_packet_tree::{Struct, StructField, TypeTag, WithFieldName, WithTypeTag};

/// A field of a struct, while its code is generated.
pub(super) struct Member<'a> {
    /// The field.
    pub(super) field: &'a StructField,

    /// The name in the code.
    pub(super) name: String,

    /// The type, without the `option` of an optional field.
    pub(super) type_tag: &'a TypeTag,

    /// The layout.
    pub(super) layout: FieldLayout,

    /// How it tells that it is present.
    pub(super) presence: FieldPresence,
}

impl Member<'_> {
    //! Properties

    /// Gets the value of the field of `value`, or of another object. (ex: `value.x`)
    fn of(&self, value: &str) -> String {
        format!("{value}.{}", self.name)
    }
}

impl FileContext<'_> {
    //! Struct Types

    /// Writes the type of the `structure` with the `name`.
    ///
    /// # Note
    /// - An optional field is an optional property, which is `undefined` when absent.
    /// - A struct without fields is an `object`, since an empty interface is any value.
    pub(crate) fn gen_struct_type(
        &mut self,
        code: &mut ScriptCode,
        name: &str,
        structure: &Struct,
    ) {
        if structure.fields().is_empty() {
            code.line(format!("export type {name} = object;"));
            return;
        }
        code.open(format!("export interface {name} {{"));
        for (index, field) in structure.fields().iter().enumerate() {
            let field_name: String = self.generator().field_name(field);
            let (prefix, annotation): (String, String) = if field.is_optional() {
                let native: String = self.native_type(field.base_type_tag());
                (format!("{field_name}?: "), format!("{native} | undefined"))
            } else {
                (
                    format!("{field_name}: "),
                    self.native_type(field.type_tag()),
                )
            };
            let doc: Vec<String> = ScriptCode::doc_lines(&Docs::of_member(field));
            Self::gen_member_doc(code, index, doc.as_slice());
            code.annotated(prefix.as_str(), annotation.as_str(), ";");
        }
        code.close("}");
    }
}

impl FileContext<'_> {
    //! Struct Codecs

    /// Generates the codec of the `structure`, after the `prefix`.
    ///
    /// # Note
    /// - A fixed-size struct has its size, and a variable-size struct `-1`.
    /// - The fields are their schema names, with `?` when optional and `??` when of an option.
    pub(crate) fn gen_struct_codec(&mut self, prefix: &str, structure: &Struct) -> String {
        let layout: StructLayout = StructLayout::new(self.layout(), structure);
        let members: Vec<Member<'_>> = self.struct_members(structure, &layout);
        let mut code: ScriptCode = ScriptCode::default();
        let is_broken: bool = code.open_declaration(prefix, "pp.struct({");
        let size: String = if layout.is_fixed_size() {
            layout.size().to_string()
        } else {
            "-1".to_string()
        };
        code.line(format!("size: {size},"));
        let fields: Vec<String> = structure
            .fields()
            .iter()
            .map(|field: &StructField| {
                let suffix: &str = match (field.is_optional(), field.base_type_tag()) {
                    (false, _) => "",
                    (true, TypeTag::Option { .. }) => "??",
                    (true, _) => "?",
                };
                let property: String = self.property_suffix(field);
                format!("'{}{suffix}{property}'", field.field_name())
            })
            .collect();
        code.array("fields: ", fields.as_slice(), ",");
        let reference: String = self.generator().form_name(structure, "Ref");
        code.line(format!("ref: () => {reference},"));
        self.gen_struct_write(&mut code, members.as_slice(), &layout);
        self.gen_struct_read(&mut code, members.as_slice(), &layout);
        self.gen_struct_check(&mut code, members.as_slice(), &layout);
        self.gen_struct_compare(&mut code, members.as_slice());
        self.gen_struct_to_json(&mut code, members.as_slice());
        self.gen_struct_read_fields(&mut code, members.as_slice());
        code.close_declaration(is_broken, "});");
        code.into()
    }

    /// Gets the members of the fields of the `structure` with its `layout`.
    pub(super) fn struct_members<'a>(
        &self,
        structure: &'a Struct,
        layout: &StructLayout,
    ) -> Vec<Member<'a>> {
        structure
            .fields()
            .iter()
            .zip(layout.fields().iter().zip(layout.presences()))
            .map(
                |(field, (field_layout, presence)): (
                    &'a StructField,
                    (&FieldLayout, &FieldPresence),
                )| Member {
                    field,
                    name: self.generator().field_name(field),
                    type_tag: field.base_type_tag(),
                    layout: *field_layout,
                    presence: *presence,
                },
            )
            .collect()
    }
}

impl FileContext<'_> {
    //! Struct Writes

    /// Writes the `write` function of a struct with the `members` and the `layout`.
    ///
    /// # Note
    /// - The fixed-size fields go first, then the bits, the end list and the entries of the tail.
    /// - An absent fixed-size field is zeros, and an absent entry of the tail is empty.
    fn gen_struct_write(
        &mut self,
        code: &mut ScriptCode,
        members: &[Member],
        layout: &StructLayout,
    ) {
        let w: String = Self::param("w", !members.is_empty());
        code.open(format!("write({w}, value, levels) {{"));
        code.line("pp.checkValue(value, levels);");
        if !layout.is_fixed_size() {
            code.line("const start = w.length;");
        }
        for member in members {
            if let FieldLayout::Bytes { size, .. } = member.layout {
                self.gen_write_fixed(code, member, size);
            }
        }
        self.gen_write_bits(code, members, layout);
        self.gen_write_tail(code, members, layout);
        if !layout.is_fixed_size() {
            code.line("w.checkLen(start);");
        }
        code.close("},");
    }

    /// Writes the fixed-size field of the `member` with the `size`.
    fn gen_write_fixed(&mut self, code: &mut ScriptCode, member: &Member, size: usize) {
        let value: String = member.of("value");
        if member.presence.is_optional() {
            code.open_if(format!("{value} !== undefined").as_str());
            self.write_value(code, member.type_tag, value.as_str());
            code.reopen("} else {");
            code.line(format!("w.reserve({size});"));
            code.close("}");
        } else {
            self.write_value(code, member.type_tag, value.as_str());
        }
    }

    /// Writes the bits of the `members`, of their presence and of their `bool` values.
    ///
    /// # Note
    /// - An absent `bool` has a value bit of 0.
    fn gen_write_bits(&mut self, code: &mut ScriptCode, members: &[Member], layout: &StructLayout) {
        let mut is_declared: bool = false;
        for bits in layout.bits() {
            let byte_bits: Vec<String> = bits
                .into_iter()
                .map(|bit: StructBit| Self::bit_term(&members[bit.field()], bit))
                .collect();
            if let [only] = byte_bits.as_slice() {
                code.line(format!("w.byte({only});"));
                continue;
            }
            for (index, bit) in byte_bits.iter().enumerate() {
                match (index, is_declared) {
                    (0, false) => code.line(format!("let bits = {bit};")),
                    (0, true) => code.line(format!("bits = {bit};")),
                    _ => code.line(format!("bits |= {bit};")),
                }
            }
            is_declared = true;
            code.line("w.byte(bits);");
        }
    }

    /// Gets the term of the `bit` of the `member`, in its byte of the bits.
    fn bit_term(member: &Member, bit: StructBit) -> String {
        let value: String = member.of("value");
        let flag: String = if bit.is_presence() {
            format!("{value} !== undefined")
        } else if member.presence.is_optional() {
            format!("{value} ?? false")
        } else {
            value
        };
        match bit.bit() {
            0 => format!("pp.bit({flag})"),
            bit => format!("pp.bit({flag}) << {bit}"),
        }
    }

    /// Writes the end list and the entries of the tail of the `members`.
    fn gen_write_tail(&mut self, code: &mut ScriptCode, members: &[Member], layout: &StructLayout) {
        let ends_count: usize = layout.ends_count();
        if ends_count > 0 {
            code.line(format!(
                "const ends = w.reserve({});",
                StructLayout::END_SIZE * ends_count
            ));
        }
        for member in members {
            let FieldLayout::Tail { index, .. } = member.layout else {
                continue;
            };
            let value: String = member.of("value");
            if member.presence.is_optional() {
                code.open_if(format!("{value} !== undefined").as_str());
                self.write_value(code, member.type_tag, value.as_str());
                code.close("}");
            } else {
                self.write_value(code, member.type_tag, value.as_str());
            }
            if index < ends_count {
                let end: String = Self::offset("ends", StructLayout::END_SIZE * index);
                code.line(format!("w.setEnd({end}, ends);"));
            }
        }
    }
}

impl FileContext<'_> {
    //! Struct Reads

    /// Writes the `read` function of a struct with the `members` and the `layout`.
    ///
    /// # Note
    /// - The header and the end list are checked first, then the unused bits and each field in
    ///   order.
    /// - An absent field is checked to be zeros, a 0 bit or an empty entry.
    fn gen_struct_read(
        &mut self,
        code: &mut ScriptCode,
        members: &[Member],
        layout: &StructLayout,
    ) {
        let has_fields: bool = !members.is_empty();
        let is_fixed: bool = layout.is_fixed_size();
        code.open(format!(
            "read({}, {}, {}, levels) {{",
            Self::param("r", has_fields),
            Self::param("start", has_fields),
            Self::param("end", !is_fixed),
        ));
        code.line("pp.checkLevels(levels);");
        let ends_count: usize = layout.ends_count();
        if !is_fixed {
            let ends_offset: usize = layout.ends_offset();
            if ends_count == 0 {
                code.line(format!("r.tail(start, end, {ends_offset}, 0);"));
            } else {
                code.line(format!(
                    "const ends = r.tail(start, end, {ends_offset}, {ends_count});"
                ));
            }
            for index in 1..=ends_count {
                code.line(format!("const t{index} = r.end(ends, {});", index - 1));
            }
        }
        if let Some((last, used)) = layout.partial_bits_byte() {
            code.line(format!(
                "r.unused({}, {used});",
                Self::offset("start", last)
            ));
        }
        let properties: Vec<(String, ScriptExpr)> = members
            .iter()
            .map(|member: &Member| (member.name.clone(), self.read_field(member, layout)))
            .collect();
        code.object_expr("return ", properties.as_slice(), ";");
        code.close("},");
    }

    /// Gets the expression that reads the field of the `member` of a struct with the `layout`.
    fn read_field(&mut self, member: &Member, layout: &StructLayout) -> ScriptExpr {
        let type_tag: &TypeTag = member.type_tag;
        let (start, end, value, absent): (String, String, ScriptExpr, String) = match member.layout
        {
            FieldLayout::Bytes { offset, size } => {
                let start: String = Self::offset("start", offset);
                let end: String = Self::offset("start", offset + size);
                let value: ScriptExpr = self.read_value(type_tag, start.as_str(), end.as_str());
                let absent: String = format!("r.absent({start}, {size})");
                (start, end, value, absent)
            }
            FieldLayout::Bit { offset, bit } => {
                let start: String = Self::offset("start", offset);
                let value: ScriptExpr = ScriptExpr::text(format!("r.bit({start}, {bit})"));
                let absent: String = format!("r.absentBit({start}, {bit})");
                (start.clone(), start, value, absent)
            }
            FieldLayout::Tail { index, .. } => {
                let (start, end): (String, String) = Self::entry(layout, index);
                let value: ScriptExpr = self.read_value(type_tag, start.as_str(), end.as_str());
                let absent: String = format!("r.empty({start}, {end})");
                (start, end, value, absent)
            }
        };
        let (test, then, otherwise): (String, ScriptExpr, ScriptExpr) = match member.presence {
            FieldPresence::Required => return value,
            FieldPresence::Bit { offset, bit } => {
                let test: String = format!("r.bit({}, {bit})", Self::offset("start", offset));
                (test, value, ScriptExpr::text(absent))
            }
            FieldPresence::Zero => {
                let test: String = format!("r.isZero({start}, {end})");
                (test, ScriptExpr::text("undefined"), value)
            }
            FieldPresence::Empty => {
                let test: String = format!("{start} === {end}");
                (test, ScriptExpr::text("undefined"), value)
            }
        };
        ScriptExpr::conditional(ScriptExpr::text(test), then, otherwise)
    }

    /// Gets the start and the end of the tail entry at the `index`, in a struct of the `layout`.
    fn entry(layout: &StructLayout, index: usize) -> (String, String) {
        let start: String = match index {
            0 => Self::offset("start", layout.size()),
            index => format!("t{index}"),
        };
        let end: String = if index == layout.ends_count() {
            "end".to_string()
        } else {
            format!("t{}", index + 1)
        };
        (start, end)
    }
}

/// A statement of the `check` function of a struct.
struct CheckStatement {
    /// The test of an `if`, when there is one.
    test: Option<String>,

    /// The check when the test is true, or always when there is no test.
    then: Option<ScriptExpr>,

    /// The check when the test is false.
    otherwise: Option<ScriptExpr>,
}

impl CheckStatement {
    //! Properties

    /// Gets the text of the statement on one line, to find the names it uses.
    fn flat(&self) -> String {
        [
            self.test.clone(),
            self.then.as_ref().map(ScriptExpr::flat),
            self.otherwise.as_ref().map(ScriptExpr::flat),
        ]
        .into_iter()
        .flatten()
        .collect::<Vec<String>>()
        .join(" ")
    }
}

impl FileContext<'_> {
    //! Struct Checks

    /// Writes the `check` function of a struct with the `members` and the `layout`.
    ///
    /// # Note
    /// - The bytes are checked like `read` checks them, without reading the values.
    /// - A value that every value of its size is valid for isn't checked.
    fn gen_struct_check(
        &mut self,
        code: &mut ScriptCode,
        members: &[Member],
        layout: &StructLayout,
    ) {
        let statements: Vec<CheckStatement> = members
            .iter()
            .filter_map(|member: &Member| self.check_field(member, layout))
            .collect();
        let flat: Vec<String> = statements.iter().map(CheckStatement::flat).collect();
        let is_fixed: bool = layout.is_fixed_size();
        let ends_count: usize = layout.ends_count();
        let used_ends: Vec<usize> = (1..=ends_count)
            .filter(|index: &usize| {
                let name: String = format!("t{index}");
                flat.iter()
                    .any(|text: &String| Self::uses(text.as_str(), name.as_str()))
            })
            .collect();
        let unused_bits: Option<(usize, usize)> = layout.partial_bits_byte();
        let has_checks: bool = !statements.is_empty() || !is_fixed || unused_bits.is_some();
        code.open(format!(
            "check({}, {}, {}, levels) {{",
            Self::param("r", has_checks),
            Self::param("start", has_checks),
            Self::param("end", !is_fixed),
        ));
        code.line("pp.checkLevels(levels);");
        if !is_fixed {
            let ends_offset: usize = layout.ends_offset();
            if used_ends.is_empty() {
                code.line(format!("r.tail(start, end, {ends_offset}, {ends_count});"));
            } else {
                code.line(format!(
                    "const ends = r.tail(start, end, {ends_offset}, {ends_count});"
                ));
            }
            for index in used_ends {
                code.line(format!("const t{index} = r.end(ends, {});", index - 1));
            }
        }
        if let Some((last, used)) = unused_bits {
            code.line(format!(
                "r.unused({}, {used});",
                Self::offset("start", last)
            ));
        }
        for statement in statements {
            match (statement.test, statement.then, statement.otherwise) {
                (None, Some(then), _) => code.expr("", &then, ";"),
                (Some(test), then, otherwise) => {
                    let test: String = match &then {
                        Some(_) => test,
                        None => format!("!{test}"),
                    };
                    code.open_if(test.as_str());
                    if let Some(then) = &then {
                        code.expr("", then, ";");
                    }
                    if let Some(otherwise) = &otherwise {
                        if then.is_some() {
                            code.reopen("} else {");
                        }
                        code.expr("", otherwise, ";");
                    }
                    code.close("}");
                }
                (None, None, _) => {}
            }
        }
        code.close("},");
    }

    /// Checks if the `text` uses the `name`, as a whole word.
    pub(crate) fn uses(text: &str, name: &str) -> bool {
        text.match_indices(name).any(|(index, _): (usize, &str)| {
            let before: Option<char> = text[..index].chars().next_back();
            let after: Option<char> = text[index + name.len()..].chars().next();
            let is_part = |c: Option<char>| -> bool {
                c.is_some_and(|c: char| c.is_ascii_alphanumeric() || c == '_' || c == '$')
            };
            !is_part(before) && !is_part(after)
        })
    }

    /// Gets the statement that checks the field of the `member` of a struct with the `layout`.
    ///
    /// # Note
    /// - A present field is checked like `read`, and an absent one to be zeros, a 0 bit or empty.
    fn check_field(&mut self, member: &Member, layout: &StructLayout) -> Option<CheckStatement> {
        let type_tag: &TypeTag = member.type_tag;
        let (start, end, check, absent): (String, String, Option<ScriptExpr>, String) =
            match member.layout {
                FieldLayout::Bytes { offset, size } => {
                    let start: String = Self::offset("start", offset);
                    let end: String = Self::offset("start", offset + size);
                    let check: Option<ScriptExpr> =
                        self.check_value(type_tag, start.as_str(), end.as_str());
                    let absent: String = format!("r.absent({start}, {size})");
                    (start, end, check, absent)
                }
                FieldLayout::Bit { offset, bit } => {
                    let start: String = Self::offset("start", offset);
                    let absent: String = format!("r.absentBit({start}, {bit})");
                    (start.clone(), start, None, absent)
                }
                FieldLayout::Tail { index, .. } => {
                    let (start, end): (String, String) = Self::entry(layout, index);
                    let check: Option<ScriptExpr> =
                        self.check_value(type_tag, start.as_str(), end.as_str());
                    let absent: String = format!("r.empty({start}, {end})");
                    (start, end, check, absent)
                }
            };
        let (test, then, otherwise): (String, Option<ScriptExpr>, Option<ScriptExpr>) =
            match member.presence {
                FieldPresence::Required => {
                    return check.map(|check: ScriptExpr| CheckStatement {
                        test: None,
                        then: Some(check),
                        otherwise: None,
                    });
                }
                FieldPresence::Bit { offset, bit } => {
                    let test: String = format!("r.bit({}, {bit})", Self::offset("start", offset));
                    (test, check, Some(ScriptExpr::text(absent)))
                }
                FieldPresence::Zero => {
                    check.as_ref()?;
                    (format!("!r.isZero({start}, {end})"), check, None)
                }
                FieldPresence::Empty => {
                    check.as_ref()?;
                    (format!("{start} !== {end}"), check, None)
                }
            };
        Some(CheckStatement {
            test: Some(test),
            then,
            otherwise,
        })
    }
}

impl FileContext<'_> {
    //! Struct Order and JSON

    /// Writes the `compare` function of a struct with the `members`, field by field in order.
    ///
    /// # Note
    /// - An absent field is before a present one.
    fn gen_struct_compare(&mut self, code: &mut ScriptCode, members: &[Member]) {
        if members.is_empty() {
            code.open("compare() {");
            code.line("return 0;");
            code.close("},");
            return;
        }
        code.open("compare(a, b) {");
        let last: usize = members.len() - 1;
        for (index, member) in members.iter().enumerate() {
            let codec: String = self.codec(member.type_tag);
            let (a, b): (String, String) = (member.of("a"), member.of("b"));
            let compare: ScriptExpr = if member.presence.is_optional() {
                ScriptExpr::call(
                    "pp.compareOptional",
                    &[codec.as_str(), a.as_str(), b.as_str()],
                )
            } else {
                ScriptExpr::call(format!("{codec}.compare"), &[a.as_str(), b.as_str()])
            };
            match index {
                index if index == last => code.expr("return ", &compare, ";"),
                0 if last == 1 => code.assign("const c = ", &compare, ";"),
                0 => code.assign("let c = ", &compare, ";"),
                _ => code.assign("c = ", &compare, ";"),
            }
            if index != last {
                code.line("if (c !== 0) return c;");
            }
        }
        code.close("},");
    }

    /// Writes the `toJson` function of a struct with the `members`.
    ///
    /// # Note
    /// - A field is named by its schema name, and an absent field is left out.
    fn gen_struct_to_json(&mut self, code: &mut ScriptCode, members: &[Member]) {
        if members.is_empty() {
            code.open("toJson() {");
            code.line("return '{}';");
            code.close("},");
            return;
        }
        code.open("toJson(value) {");
        code.line("let json = '';");
        for member in members {
            let codec: String = self.codec(member.type_tag);
            let value: String = member.of("value");
            let json: ScriptExpr =
                Self::field_json(member.field.field_name().value(), &codec, &value);
            if member.presence.is_optional() {
                code.open_if(format!("{value} !== undefined").as_str());
                code.assign("json += ", &json, ";");
                code.close("}");
            } else {
                code.assign("json += ", &json, ";");
            }
        }
        code.line("return '{' + json.slice(1) + '}';");
        code.close("},");
    }

    /// Writes the `readFields` function of a struct with the `members`.
    fn gen_struct_read_fields(&mut self, code: &mut ScriptCode, members: &[Member]) {
        if members.is_empty() {
            code.open("readFields() {");
            code.line("return {};");
            code.close("},");
            return;
        }
        code.open("readFields(f, levels) {");
        let properties: Vec<(String, ScriptExpr)> = members
            .iter()
            .enumerate()
            .map(|(index, member): (usize, &Member)| {
                let codec: String = self.codec(member.type_tag);
                let read: &str = if member.presence.is_optional() {
                    "pp.field"
                } else {
                    "pp.required"
                };
                let field: String = format!("f[{index}]");
                let value: ScriptExpr = ScriptExpr::call(read, &[&codec, &field, "levels"]);
                (member.name.clone(), value)
            })
            .collect();
        code.object_expr("return ", properties.as_slice(), ";");
        code.close("},");
    }
}
