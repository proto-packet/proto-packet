use crate::c::{CContext, CGenerator, CMember, CTypeDec};
use crate::{
    FieldLayout, FieldPresence, StructLayout, enum_tag_order, message_tag_order, variant_tag_order,
};
use proto_packet_tree::TypeDec;

impl CGenerator {
    //! Descriptors

    /// Writes the `pp_type` of the struct of the `type_dec`, with its info and its fields.
    pub(crate) fn write_struct_type(
        &self,
        context: &CContext<'_>,
        type_dec: &CTypeDec<'_>,
        code: &mut String,
    ) {
        let TypeDec::Struct(structure) = type_dec.type_dec else {
            return;
        };
        let name: &str = context.type_dec_name(type_dec);
        let layout: StructLayout = StructLayout::new(context.layout(), structure);
        let members: Vec<CMember<'_>> = context.members(type_dec.type_dec);
        let entries: Vec<Vec<String>> = members
            .iter()
            .zip(layout.fields().iter().zip(layout.presences()))
            .map(
                |(member, (field, presence)): (&CMember<'_>, (&FieldLayout, &FieldPresence))| {
                    self.struct_field_items(context, name, member, *field, *presence)
                },
            )
            .collect();
        let fields: String = self.write_entries(code, name, "pp_struct_field", "fields", &entries);
        let info: Vec<String> = Self::struct_info(&layout, members.len(), fields);
        self.write_info(code, name, "pp_struct_info", &info);
        self.write_named_type(context, type_dec, "PP_KIND_STRUCT", code);
    }

    /// Gets the items of the `pp_struct_info` of the `layout`, with the `count` of its `fields`.
    fn struct_info(layout: &StructLayout, count: usize, fields: String) -> Vec<String> {
        let ends: usize = if layout.is_fixed_size() {
            0
        } else {
            layout.ends_count() + 1
        };
        vec![
            count.to_string(),
            fields,
            layout.size().to_string(),
            layout.ends_offset().to_string(),
            ends.to_string(),
            layout.bit_count().to_string(),
            layout.bits_offset().to_string(),
        ]
    }

    /// Gets the items of the `pp_struct_field` of the `member` of the struct with the `name`.
    fn struct_field_items(
        &self,
        context: &CContext<'_>,
        name: &str,
        member: &CMember<'_>,
        field: FieldLayout,
        presence: FieldPresence,
    ) -> Vec<String> {
        let (layout, bit, place): (&str, u8, usize) = match field {
            FieldLayout::Bytes { offset, .. } => ("PP_FIELD_BYTES", 0, offset),
            FieldLayout::Bit { offset, bit } => ("PP_FIELD_BIT", bit, offset),
            FieldLayout::Tail { index, .. } => ("PP_FIELD_TAIL", 0, index),
        };
        let (presence, presence_bit, presence_offset): (&str, u8, usize) = match presence {
            FieldPresence::Required => ("PP_PRESENCE_REQUIRED", 0, 0),
            FieldPresence::Bit { offset, bit } => ("PP_PRESENCE_BIT", bit, offset),
            FieldPresence::Zero => ("PP_PRESENCE_ZERO", 0, 0),
            FieldPresence::Empty => ("PP_PRESENCE_EMPTY", 0, 0),
        };
        vec![
            self.string_literal(member.name.value()),
            self.member_descriptor(context, member),
            format!("offsetof({name}, {})", member.member),
            layout.to_string(),
            bit.to_string(),
            presence.to_string(),
            presence_bit.to_string(),
            place.to_string(),
            presence_offset.to_string(),
        ]
    }

    /// Gets the address of the `pp_type` of the `member`, or `NULL` when it has no value.
    fn member_descriptor(&self, context: &CContext<'_>, member: &CMember<'_>) -> String {
        match &member.c_type {
            Some(c_type) => format!("&{}", context.descriptor(c_type)),
            None => "NULL".to_string(),
        }
    }

    /// Writes the `pp_type` of the message of the `type_dec`, with its info and its fields.
    ///
    /// # Note
    /// - The fields are in tag order, with the order of their declarations when it differs.
    pub(crate) fn write_message_type(
        &self,
        context: &CContext<'_>,
        type_dec: &CTypeDec<'_>,
        code: &mut String,
    ) {
        let TypeDec::Message(message) = type_dec.type_dec else {
            return;
        };
        let name: &str = context.type_dec_name(type_dec);
        let members: Vec<CMember<'_>> = context.members(type_dec.type_dec);
        let by_tag: Vec<usize> = message_tag_order(message);
        let entries: Vec<Vec<String>> = by_tag
            .iter()
            .map(|index: &usize| {
                let member: &CMember<'_> = &members[*index];
                vec![
                    self.string_literal(member.name.value()),
                    self.member_descriptor(context, member),
                    format!("offsetof({name}, {})", member.member),
                    member.tag.to_string(),
                ]
            })
            .collect();
        let fields: String = self.write_entries(code, name, "pp_message_field", "fields", &entries);
        let order: String = self.write_order(code, name, &by_tag);
        let info: Vec<String> = vec![
            members.len().to_string(),
            fields,
            order,
            format!("offsetof({name}, unknown_fields)"),
        ];
        self.write_info(code, name, "pp_message_info", &info);
        self.write_named_type(context, type_dec, "PP_KIND_MESSAGE", code);
    }

    /// Writes the index in tag order of each field in declaration order, and gets its name.
    ///
    /// # Note
    /// - Fields declared in tag order have no list, and get `NULL`.
    fn write_order(&self, code: &mut String, name: &str, by_tag: &[usize]) -> String {
        if by_tag
            .iter()
            .enumerate()
            .all(|(index, member): (usize, &usize)| index == *member)
        {
            return "NULL".to_string();
        }
        let mut positions: Vec<usize> = vec![0; by_tag.len()];
        for (position, member) in by_tag.iter().enumerate() {
            positions[*member] = position;
        }
        let items: Vec<String> = positions.iter().map(usize::to_string).collect();
        code.push('\n');
        let head: String = format!("static const uint16_t {name}_order[] = {{");
        self.write_list(code, 0, head.as_str(), &items, "};", true);
        format!("{name}_order")
    }

    /// Writes the `pp_type` of the variant of the `type_dec`, with its info and its cases.
    pub(crate) fn write_variant_type(
        &self,
        context: &CContext<'_>,
        type_dec: &CTypeDec<'_>,
        code: &mut String,
    ) {
        let TypeDec::Variant(variant) = type_dec.type_dec else {
            return;
        };
        let name: &str = context.type_dec_name(type_dec);
        let members: Vec<CMember<'_>> = context.members(type_dec.type_dec);
        let entries: Vec<Vec<String>> = variant_tag_order(variant)
            .iter()
            .map(|index: &usize| {
                let member: &CMember<'_> = &members[*index];
                vec![
                    self.string_literal(member.name.value()),
                    self.member_descriptor(context, member),
                    member.tag.to_string(),
                ]
            })
            .collect();
        let cases: String = self.write_entries(code, name, "pp_variant_case", "cases", &entries);
        let info: Vec<String> = vec![
            members.len().to_string(),
            cases,
            format!("offsetof({name}, unknown)"),
        ];
        self.write_info(code, name, "pp_variant_info", &info);
        self.write_named_type(context, type_dec, "PP_KIND_VARIANT", code);
    }

    /// Writes the `pp_type` of the enum of the `type_dec`, with its info and its cases.
    pub(crate) fn write_enum_type(
        &self,
        context: &CContext<'_>,
        type_dec: &CTypeDec<'_>,
        code: &mut String,
    ) {
        let TypeDec::Enum(enumeration) = type_dec.type_dec else {
            return;
        };
        let name: &str = context.type_dec_name(type_dec);
        let members: Vec<CMember<'_>> = context.members(type_dec.type_dec);
        let entries: Vec<Vec<String>> = enum_tag_order(enumeration)
            .iter()
            .map(|index: &usize| {
                let member: &CMember<'_> = &members[*index];
                vec![
                    member.tag.to_string(),
                    self.string_literal(member.name.value()),
                ]
            })
            .collect();
        let cases: String = self.write_entries(code, name, "pp_enum_case", "cases", &entries);
        self.write_info(
            code,
            name,
            "pp_enum_info",
            &[members.len().to_string(), cases],
        );
        self.write_named_type(context, type_dec, "PP_KIND_ENUM", code);
    }

    /// Writes the array of the `entries` of the type with the `name`, and gets its name.
    ///
    /// # Note
    /// - A C array can't be empty, so no entries have no array, and get `NULL`.
    /// - Entries that are each on one line can be in columns. (see [Self::write_braced_items])
    pub(crate) fn write_entries(
        &self,
        code: &mut String,
        name: &str,
        entry_type: &str,
        suffix: &str,
        entries: &[Vec<String>],
    ) -> String {
        if entries.is_empty() {
            return "NULL".to_string();
        }
        code.push_str(&format!(
            "\nstatic const {entry_type} {name}_{suffix}[] = {{\n"
        ));
        let lines: Vec<String> = entries
            .iter()
            .map(|entry: &Vec<String>| format!("{{{}}}", entry.join(", ")))
            .collect();
        if lines
            .iter()
            .all(|line: &String| Self::INDENT.len() + line.chars().count() < Self::LINE_LEN)
        {
            self.write_braced_items(code, Self::INDENT, &lines);
        } else {
            for entry in entries {
                self.write_list(code, 1, "{", entry, "},", true);
            }
        }
        code.push_str("};\n");
        format!("{name}_{suffix}")
    }

    /// Writes the info of the type with the `name`, with the `items`.
    fn write_info(&self, code: &mut String, name: &str, info_type: &str, items: &[String]) {
        code.push('\n');
        let head: String = format!("static const {info_type} {name}_info = {{");
        self.write_list(code, 0, head.as_str(), items, "};", true);
    }
}
