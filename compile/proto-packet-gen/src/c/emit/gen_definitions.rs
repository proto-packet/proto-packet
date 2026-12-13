use crate::c::{CContext, CGenerator, CMember, CType, CTypeDec};
use crate::{Docs, SchemaWriter};

impl CGenerator {
    //! Definitions

    /// Writes the doc comment of the `type_dec`.
    pub(crate) fn write_type_doc(&self, type_dec: &CTypeDec<'_>, code: &mut String) {
        self.write_doc(code, 0, &self.doc_lines(&Docs::of_type(type_dec.type_dec)));
    }

    /// Writes the enum of the `type_dec`: a `uint16_t` of the tag, & a constant of each case.
    ///
    /// # Note
    /// - An enum is a tag number, so a tag the code doesn't know is kept as it is.
    pub(crate) fn write_enum(
        &self,
        context: &CContext<'_>,
        type_dec: &CTypeDec<'_>,
        code: &mut String,
    ) {
        let name: &str = context.type_dec_name(type_dec);
        self.write_type_doc(type_dec, code);
        self.write_declaration(code, 0, format!("typedef uint16_t {name}").as_str(), ";");
        let members: Vec<CMember<'_>> = context.members(type_dec.type_dec);
        if members.is_empty() {
            return;
        }
        code.push_str("\nenum {\n");
        for (index, member) in members.iter().enumerate() {
            self.write_member_doc(member, index, 1, code);
            self.write_constant(member, code);
        }
        code.push_str("};\n");
    }

    /// Writes the constant of the tag of the `member`, on 2 lines when it is too long for 1.
    fn write_constant(&self, member: &CMember<'_>, code: &mut String) {
        let line: String = format!("{}{} = {},", Self::INDENT, member.constant, member.tag);
        if line.chars().count() > Self::LINE_LEN {
            code.push_str(&format!("{}{} =\n", Self::INDENT, member.constant));
            code.push_str(&format!(
                "{}{}{},\n",
                Self::INDENT,
                Self::INDENT,
                member.tag
            ));
        } else {
            code.push_str(&line);
            code.push('\n');
        }
    }

    /// Writes the doc comment of the `member` with the `index`, at the `level`.
    ///
    /// # Note
    /// - A blank line goes before each member with a doc but the first.
    fn write_member_doc(
        &self,
        member: &CMember<'_>,
        index: usize,
        level: usize,
        code: &mut String,
    ) {
        let lines: Vec<String> = self.doc_lines(&member.docs);
        if lines.is_empty() {
            return;
        }
        if index > 0 {
            code.push('\n');
        }
        self.write_doc(code, level, &lines);
    }

    /// Writes the member of a C struct of the `c_type`, with the `name`.
    fn write_member(
        &self,
        context: &CContext<'_>,
        c_type: &CType,
        name: &str,
        level: usize,
        code: &mut String,
    ) {
        self.write_declaration(code, level, context.declare(c_type, name).as_str(), ";");
    }

    /// Writes the C struct of the struct of the `type_dec`.
    ///
    /// # Note
    /// - A struct with no fields has a byte, since a C struct can't be empty.
    pub(crate) fn write_struct(
        &self,
        context: &CContext<'_>,
        type_dec: &CTypeDec<'_>,
        code: &mut String,
    ) {
        self.write_type_doc(type_dec, code);
        code.push_str(&format!("struct {} {{\n", context.type_dec_name(type_dec)));
        let members: Vec<CMember<'_>> = context.members(type_dec.type_dec);
        if members.is_empty() {
            self.write_doc(code, 1, &["A C struct can't be empty.".to_string()]);
            code.push_str(&format!("{}char unused;\n", Self::INDENT));
        }
        for (index, member) in members.iter().enumerate() {
            if let Some(c_type) = &member.c_type {
                self.write_member_doc(member, index, 1, code);
                self.write_member(context, c_type, &member.member, 1, code);
            }
        }
        code.push_str("};\n");
    }

    /// Writes the C struct of the message of the `type_dec`.
    ///
    /// # Note
    /// - Each field is an option, or a pointer that is `NULL` when it is absent.
    pub(crate) fn write_message(
        &self,
        context: &CContext<'_>,
        type_dec: &CTypeDec<'_>,
        code: &mut String,
    ) {
        self.write_type_doc(type_dec, code);
        code.push_str(&format!("struct {} {{\n", context.type_dec_name(type_dec)));
        let members: Vec<CMember<'_>> = context.members(type_dec.type_dec);
        for (index, member) in members.iter().enumerate() {
            if let Some(c_type) = &member.c_type {
                self.write_member_doc(member, index, 1, code);
                self.write_member(context, c_type, &member.member, 1, code);
            }
        }
        if !members.is_empty() {
            code.push('\n');
        }
        self.write_doc(
            code,
            1,
            &["The fields the code doesn't know, which are written back as they are.".to_string()],
        );
        code.push_str(&format!(
            "{}pp_unknown_fields unknown_fields;\n",
            Self::INDENT
        ));
        code.push_str("};\n");
    }

    /// Writes the C struct of the variant of the `type_dec`: its tag number & a union of its cases.
    ///
    /// # Note
    /// - The value of a case the code doesn't know is kept as its bytes.
    /// - A case without a value has its docs on its constant, since it has no union member.
    pub(crate) fn write_variant(
        &self,
        context: &CContext<'_>,
        type_dec: &CTypeDec<'_>,
        code: &mut String,
    ) {
        let name: &str = context.type_dec_name(type_dec);
        self.write_type_doc(type_dec, code);
        code.push_str(&format!("struct {name} {{\n"));
        self.write_doc(code, 1, &["The tag number of the case.".to_string()]);
        code.push_str(&format!("{}uint16_t tag;\n\n", Self::INDENT));
        self.write_doc(code, 1, &["The value of the case.".to_string()]);
        code.push_str(&format!("{}union {{\n", Self::INDENT));
        let members: Vec<CMember<'_>> = context.members(type_dec.type_dec);
        self.write_cases(context, &members, code);
        code.push_str(&format!("{}}};\n}};\n", Self::INDENT));
        if !members.is_empty() {
            code.push_str("\nenum {\n");
            for (index, member) in members.iter().enumerate() {
                if member.c_type.is_none() {
                    self.write_member_doc(member, index, 1, code);
                }
                self.write_constant(member, code);
            }
            code.push_str("};\n");
        }
    }

    /// Writes the union members of the cases with values of the `members`, & of unknown cases.
    fn write_cases(&self, context: &CContext<'_>, members: &[CMember<'_>], code: &mut String) {
        let mut index: usize = 0;
        for member in members {
            if let Some(c_type) = &member.c_type {
                self.write_member_doc(member, index, 2, code);
                self.write_member(context, c_type, &member.member, 2, code);
                index += 1;
            }
        }
        if index > 0 {
            code.push('\n');
        }
        let unknown: String = "The bytes of a case the code doesn't know.".to_string();
        self.write_doc(code, 2, &[unknown]);
        code.push_str(&format!(
            "{}{}pp_bytes unknown;\n",
            Self::INDENT,
            Self::INDENT
        ));
    }

    /// Writes the C struct of the shape with the `atom`: a list, a set, a map or an option.
    pub(crate) fn write_shape(&self, context: &CContext<'_>, atom: &str, code: &mut String) {
        let Some((c_type, _)) = context.shapes().get(atom) else {
            return;
        };
        let name: String = format!("{}{atom}", context.prefix());
        let text: String = SchemaWriter.type_tag_text(&c_type.type_tag());
        self.write_doc(code, 0, &[format!("The C type of `{text}`.")]);
        code.push_str(&format!("struct {name} {{\n"));
        match c_type {
            CType::List(base) | CType::Set(base) => {
                self.write_member(context, base, "*data", 1, code);
                code.push_str(&format!("{}size_t len;\n", Self::INDENT));
            }
            CType::Map(_, _) => {
                self.write_declaration(code, 1, format!("{name}_Entry *data").as_str(), ";");
                code.push_str(&format!("{}size_t len;\n", Self::INDENT));
            }
            CType::Option(base) => {
                code.push_str(&format!("{}bool present;\n", Self::INDENT));
                self.write_member(context, base, "value", 1, code);
            }
            _ => {}
        }
        code.push_str("};\n");
    }

    /// Writes the C struct of an entry of the map with the `atom`.
    pub(crate) fn write_entry(&self, context: &CContext<'_>, atom: &str, code: &mut String) {
        let Some((CType::Map(key, value), _)) = context.shapes().get(atom) else {
            return;
        };
        let name: String = format!("{}{atom}_Entry", context.prefix());
        self.write_doc(
            code,
            0,
            &[format!("An entry of a `{}{atom}`.", context.prefix())],
        );
        code.push_str(&format!("struct {name} {{\n"));
        self.write_member(context, key, "key", 1, code);
        self.write_member(context, value, "value", 1, code);
        code.push_str("};\n");
    }
}
