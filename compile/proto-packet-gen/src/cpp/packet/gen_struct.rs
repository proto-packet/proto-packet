use crate::cpp::{
    Check, CodecLevels, CppGenerator, FormsCode, FunctionDef, Indented, LambdaCall, ProjectContext,
    Specialization, TypeCode, uses,
};
use crate::{FieldLayout, FieldPresence, StructBit, StructLayout};
use code_gen::cpp::{Access, Class, Field, WithAccess, WithComments};
use code_gen::{Block, Statement, WithStatements};
use proto_packet_tree::{
    QualifiedNameRef, Struct, StructField, TypeDec, WithFieldName, WithTypeTag,
};

/// A field of a struct, with what its code needs.
pub(super) struct StructMember<'a> {
    /// The C++ identifier.
    pub(super) ident: String,

    /// The name in the schema, which is its name in JSON.
    pub(super) name: &'a str,

    /// The codec of its value, without its outer option.
    pub(super) codec: String,

    /// The codec of its optional value, with its outer option.
    pub(super) slot_codec: String,

    /// The codec of its value, in the namespace of the type.
    pub(super) form_codec: String,

    /// The codec of its optional value, in the namespace of the type.
    pub(super) form_slot_codec: String,

    /// The layout.
    pub(super) layout: FieldLayout,

    /// How it tells that it is present.
    pub(super) presence: FieldPresence,

    /// The field.
    pub(super) field: &'a StructField,
}

impl CppGenerator {
    //! Structs

    /// Generates the code of the `structure` with the linked `name`.
    pub(crate) fn gen_struct(
        &self,
        cx: &ProjectContext,
        name: QualifiedNameRef<'_>,
        type_dec: &TypeDec,
        structure: &Struct,
    ) -> TypeCode {
        let cpp_name: &str = cx.type_cpp_name(name);
        let cpp_type: String = self.qualified_name(cx, name);
        let layout: StructLayout = StructLayout::new(cx.layout(), structure);
        let members: Vec<StructMember<'_>> = self.struct_members(cx, structure, &layout);
        let levels: CodecLevels = self.codec_levels(cx, name);
        let is_plain: bool = cx.is_self_built(name);
        let mut native: Vec<Box<dyn Statement>> =
            vec![Box::new(self.struct_class(cx, type_dec, structure))];
        native.extend(self.operator_decs(cpp_name, false));
        let base: String = if layout.is_fixed_size() {
            format!("FixedTraits<{}>", layout.size())
        } else {
            "Traits".to_string()
        };
        let codec: Specialization = Specialization::new(format!("Type<{cpp_type}>"))
            .with_comment(format!(" The codec of `{cpp_name}`."))
            .with_base(base)
            .with_body(
                self.codec_body(cx, name, None, layout.is_fixed_size(), !is_plain)
                    .with_statement(self.for_each_field_dec()),
            );
        let operators: Vec<Box<dyn Statement>> = vec![
            Box::new(self.equal_operator(cpp_name, self.struct_equal(&members))),
            Box::new(self.compare_operator(cpp_name, self.struct_compare(&members))),
        ];
        let mut functions: Vec<Box<dyn Statement>> =
            self.struct_functions(cpp_type.as_str(), &layout, &members, levels);
        if !is_plain {
            functions.push(Box::new(self.builder_function(
                &cpp_type,
                "measure",
                levels,
                self.struct_measure(&layout, &members, true, levels),
            )));
            functions.push(Box::new(self.builder_function(
                &cpp_type,
                "write",
                levels,
                self.struct_write(&layout, &members, true),
            )));
        }
        functions.push(Box::new(
            self.for_each_field_function(
                &cpp_type,
                members
                    .iter()
                    .map(|member: &StructMember<'_>| (member.ident.as_str(), member.name, 0)),
            ),
        ));
        let forms: FormsCode = self.struct_forms(cx, name, &members);
        TypeCode {
            native: self.spaced(native),
            codec,
            operators: self.spaced(operators),
            functions: self.spaced(functions),
            forms: self.spaced(forms.classes),
            form_functions: self.spaced(forms.definitions),
        }
    }

    /// Gets the members of the `structure` with the `layout`.
    fn struct_members<'a>(
        &self,
        cx: &ProjectContext,
        structure: &'a Struct,
        layout: &StructLayout,
    ) -> Vec<StructMember<'a>> {
        structure
            .fields()
            .iter()
            .enumerate()
            .map(|(index, field): (usize, &'a StructField)| {
                let scope: &str = Self::CODEC_SCOPE;
                StructMember {
                    ident: self.field_ident(field),
                    name: field.field_name().value(),
                    codec: self.field_codec(cx, field, ""),
                    slot_codec: self.member_codec(cx, field.type_tag(), field.is_boxed()),
                    form_codec: self.field_codec(cx, field, scope),
                    form_slot_codec: self.scoped_member_codec(
                        cx,
                        field.type_tag(),
                        field.is_boxed(),
                        scope,
                    ),
                    layout: layout.fields()[index],
                    presence: layout.presences()[index],
                    field,
                }
            })
            .collect()
    }

    /// Gets the codec of the value of the `field`, without its outer option, after the `scope`.
    fn field_codec(&self, cx: &ProjectContext, field: &StructField, scope: &str) -> String {
        let base: String = self.scoped_codec(cx, field.base_type_tag(), scope);
        if cx
            .layout()
            .is_held_boxed(field.is_boxed(), field.type_tag())
        {
            format!("{scope}Boxed<{base}>")
        } else {
            base
        }
    }

    /// Gets the C++ struct of the `structure`.
    fn struct_class(&self, cx: &ProjectContext, type_dec: &TypeDec, structure: &Struct) -> Class {
        let name: String = self.deprecated_name(Self::LANGUAGE.type_name(type_dec), type_dec);
        let mut class: Class = Class::from(name).with_struct(true);
        for comment in self.type_docs(type_dec) {
            class.add_comment(comment);
        }
        for field in structure.fields() {
            let member_type: String = self.deprecated_name(
                &self.member_type(cx, field.type_tag(), field.is_boxed()),
                field,
            );
            let mut member: Field =
                Field::from((self.field_ident(field), member_type)).with_access(Access::Public);
            if let Some(value) = self.default_value(cx, field.type_tag(), field.is_boxed()) {
                member.set_default_value(value);
            }
            for comment in self.member_docs(field) {
                member.add_comment(comment);
            }
            class.add_field(member);
        }
        class
    }
}

impl CppGenerator {
    //! Struct Operators

    /// Gets the body of the `==` operator of a struct with the `members`.
    fn struct_equal(&self, members: &[StructMember<'_>]) -> Block {
        if members.is_empty() {
            return Block::default().with_semi("return true");
        }
        let mut block: Block = Block::default();
        for (index, member) in members.iter().enumerate() {
            let ident: &str = member.ident.as_str();
            let start: &str = if index == 0 { "return " } else { "       " };
            let end: &str = if index + 1 == members.len() {
                ";"
            } else {
                " &&"
            };
            block.add_literal(format!(
                "{start}proto_packet::equal(a.{ident}, b.{ident}){end}"
            ));
        }
        block
    }

    /// Gets the body of the `<=>` operator of a struct with the `members`.
    ///
    /// # Note
    /// - The fields are compared in their declared order.
    fn struct_compare(&self, members: &[StructMember<'_>]) -> Block {
        let mut block: Block = Block::default();
        let Some((last, rest)) = members.split_last() else {
            return block.with_semi("return std::strong_ordering::equal");
        };
        for member in rest {
            let ident: &str = member.ident.as_str();
            block.add_literal(format!(
                "if (const std::strong_ordering order = proto_packet::compare(a.{ident}, \
                 b.{ident}); order != 0) {{"
            ));
            block.add_literal("    return order;");
            block.add_literal("}");
        }
        let ident: &str = last.ident.as_str();
        block.with_semi(format!(
            "return proto_packet::compare(a.{ident}, b.{ident})"
        ))
    }
}

impl CppGenerator {
    //! Struct Codec Functions

    /// Gets the definitions of the functions of the codec of a struct with the `levels`.
    fn struct_functions(
        &self,
        cpp_type: &str,
        layout: &StructLayout,
        members: &[StructMember<'_>],
        levels: CodecLevels,
    ) -> Vec<Box<dyn Statement>> {
        let arg: &str = levels.arg();
        let mut functions: Vec<FunctionDef> = vec![
            self.codec_function(
                cpp_type,
                "measure",
                levels,
                self.struct_measure(layout, members, false, levels),
            ),
            self.codec_function(
                cpp_type,
                "write",
                levels,
                self.struct_write(layout, members, false),
            ),
        ];
        if layout.is_fixed_size() {
            functions.push(self.codec_function(
                cpp_type,
                "read_fixed",
                levels,
                self.struct_read(layout, members, levels),
            ));
            functions.push(self.codec_function(
                cpp_type,
                "read",
                levels,
                Block::default().with_semi(format!("return read_exact<Type>(bytes, value{arg})")),
            ));
        } else {
            functions.push(self.codec_function(
                cpp_type,
                "read",
                levels,
                self.struct_read(layout, members, levels),
            ));
        }
        functions.push(self.codec_function(
            cpp_type,
            "write_json",
            levels,
            self.struct_write_json(members),
        ));
        functions.push(self.codec_function(
            cpp_type,
            "read_json",
            levels,
            self.struct_read_json(members, levels),
        ));
        if layout.is_fixed_size() {
            functions.push(self.validate_function(
                cpp_type,
                "validate_fixed",
                levels,
                self.struct_validate(layout, members, levels),
            ));
            functions.push(self.validate_function(
                cpp_type,
                "validate",
                levels,
                Block::default().with_semi(format!("return check_exact<Type>(bytes{arg})")),
            ));
        } else {
            functions.push(self.validate_function(
                cpp_type,
                "validate",
                levels,
                self.struct_validate(layout, members, levels),
            ));
        }
        functions
            .into_iter()
            .map(|function: FunctionDef| Box::new(function) as Box<dyn Statement>)
            .collect()
    }

    /// Gets the body of the `measure` function of a struct, or of its builder if `is_source`.
    ///
    /// # Note
    /// - The size starts as the bits and the end list, and each field adds its own size.
    /// - A `bool` field is a bit, so it adds nothing.
    /// - A struct of only bits has the size of its layout.
    /// - A builder's field is any source of its value. (see `proto_packet::codec::measure_source`)
    pub(super) fn struct_measure(
        &self,
        layout: &StructLayout,
        members: &[StructMember<'_>],
        is_source: bool,
        levels: CodecLevels,
    ) -> Block {
        let mut block: Block = levels.enter();
        if members
            .iter()
            .all(|member: &StructMember<'_>| matches!(member.layout, FieldLayout::Bit { .. }))
        {
            block.add_semi(format!("len += {}", layout.size()));
            return block.with_semi("return Error::None");
        }
        let byte_sizes: usize = members
            .iter()
            .map(|member: &StructMember<'_>| match member.layout {
                FieldLayout::Bytes { size, .. } => size,
                FieldLayout::Bit { .. } | FieldLayout::Tail { .. } => 0,
            })
            .sum();
        block.add_semi(format!(
            "std::size_t total = {}",
            layout.size() - byte_sizes
        ));
        for member in members {
            if matches!(member.layout, FieldLayout::Bit { .. }) {
                continue;
            }
            let value: String = format!("value.{}", member.ident);
            block.add_statement(Check::new(match member.presence {
                FieldPresence::Required => {
                    self.measure_call(&member.codec, &value, "total", is_source, levels)
                }
                FieldPresence::Bit { .. } => {
                    let function: &str = if is_source {
                        "measure_slot_source"
                    } else {
                        "measure_slot"
                    };
                    format!(
                        "{function}<{}>({value}, total{})",
                        member.codec,
                        levels.arg()
                    )
                }
                FieldPresence::Zero | FieldPresence::Empty => {
                    self.measure_call(&member.slot_codec, &value, "total", is_source, levels)
                }
            }));
        }
        if !layout.is_fixed_size() {
            block.add_statement(Check::new("check_size(total)"));
        }
        block.add_semi("len += total");
        block.with_semi("return Error::None")
    }

    /// Gets the body of the `write` function of a struct, or of its builder if `is_source`.
    ///
    /// # Note
    /// - The fixed-size fields are written at their offsets, then the bits, then the tail.
    pub(super) fn struct_write(
        &self,
        layout: &StructLayout,
        members: &[StructMember<'_>],
        is_source: bool,
    ) -> Block {
        let mut block: Block = Block::default();
        let slot: &str = if is_source {
            "write_slot_source"
        } else {
            "write_slot"
        };
        for member in members {
            if let FieldLayout::Bytes { offset, .. } = member.layout {
                let value: String = format!("value.{}", member.ident);
                let at: String = self.at("out", offset);
                block.add_semi(match member.presence {
                    FieldPresence::Required => {
                        self.write_call(&member.codec, &value, &at, is_source)
                    }
                    FieldPresence::Bit { .. } => {
                        format!("{slot}<{}>({value}, {at})", member.codec)
                    }
                    FieldPresence::Zero | FieldPresence::Empty => {
                        self.write_call(&member.slot_codec, &value, &at, is_source)
                    }
                });
            }
        }
        for (index, terms) in self.bit_terms(layout, members).into_iter().enumerate() {
            block.add_semi(format!(
                "out[{}] = static_cast<std::uint8_t>({})",
                layout.bits_offset() + index,
                terms.join(" | ")
            ));
        }
        let tail: Vec<&StructMember<'_>> = members
            .iter()
            .filter(|member: &&StructMember<'_>| matches!(member.layout, FieldLayout::Tail { .. }))
            .collect();
        if tail.is_empty() {
            return block.with_semi(format!("return {}", self.at("out", layout.size())));
        }
        block.add_semi(format!(
            "EntryWriter entries({}, {})",
            self.at("out", layout.ends_offset()),
            tail.len()
        ));
        for member in tail {
            let value: String = format!("value.{}", member.ident);
            let write: String = match member.presence {
                FieldPresence::Required => {
                    self.write_call(&member.codec, &value, "entries.out()", is_source)
                }
                FieldPresence::Bit { .. } => {
                    format!("{slot}<{}>({value}, entries.out())", member.codec)
                }
                FieldPresence::Zero | FieldPresence::Empty => {
                    self.write_call(&member.slot_codec, &value, "entries.out()", is_source)
                }
            };
            block.add_semi(format!("entries.end({write})"));
        }
        block.with_semi("return entries.out()")
    }

    /// Gets the terms of each byte of the bits of a struct, which are or-ed together.
    ///
    /// # Note
    /// - A presence bit is set when its field is present.
    /// - The bit of a `bool` field is its value, and 0 when an optional one is absent.
    fn bit_terms(&self, layout: &StructLayout, members: &[StructMember<'_>]) -> Vec<Vec<String>> {
        layout
            .bits()
            .into_iter()
            .map(|bits: Vec<StructBit>| {
                bits.into_iter()
                    .map(|bit: StructBit| self.bit_term(&members[bit.field()], bit))
                    .collect()
            })
            .collect()
    }

    /// Gets the term of the `bit` of the `member`, in its byte of the bits.
    fn bit_term(&self, member: &StructMember<'_>, bit: StructBit) -> String {
        let ident: &str = member.ident.as_str();
        let value: String = if bit.is_presence() {
            format!("value.{ident}")
        } else if member.presence.is_optional() {
            format!("value.{ident}.value_or(false)")
        } else {
            format!("value.{ident}")
        };
        format!("({value} ? {}U : 0U)", 1 << bit.bit())
    }

    /// Gets the body of the function that reads a struct.
    ///
    /// # Note
    /// - A fixed-size struct is read at the pointer `p`, and any other from its `bytes`.
    /// - The unused bits of the last byte of the bits are zeros.
    fn struct_read(
        &self,
        layout: &StructLayout,
        members: &[StructMember<'_>],
        levels: CodecLevels,
    ) -> Block {
        let arg: &str = levels.arg();
        let mut block: Block = levels.enter();
        let is_fixed: bool = layout.is_fixed_size();
        if !is_fixed && layout.size() > 0 {
            block.add_statement(Check::new(format!(
                "check_header(bytes, {})",
                layout.size()
            )));
        }
        if !is_fixed && layout.ends_offset() > 0 {
            block.add_semi("const std::uint8_t* p = bytes.data()");
        }
        for member in members {
            let ident: &str = member.ident.as_str();
            match (member.layout, member.presence) {
                (FieldLayout::Bytes { offset, .. }, presence) => {
                    let at: String = self.at("p", offset);
                    block.add_statement(Check::new(match presence {
                        FieldPresence::Required => format!(
                            "read_fixed_value<{}>({at}, value.{ident}{arg})",
                            member.codec
                        ),
                        FieldPresence::Bit { offset, bit } => format!(
                            "read_fixed_slot<{}>({at}, value.{ident}, {}{arg})",
                            member.codec,
                            self.bit_test(offset, bit)
                        ),
                        FieldPresence::Zero | FieldPresence::Empty => format!(
                            "read_fixed_value<{}>({at}, value.{ident}{arg})",
                            member.slot_codec
                        ),
                    }));
                }
                (FieldLayout::Bit { offset, bit }, FieldPresence::Bit { offset: o, bit: b }) => {
                    block.add_statement(Check::new(format!(
                        "read_bit_slot(value.{ident}, {}, {})",
                        self.bit_test(o, b),
                        self.bit_test(offset, bit)
                    )));
                }
                (FieldLayout::Bit { offset, bit }, _) => {
                    block.add_semi(format!("value.{ident} = {}", self.bit_test(offset, bit)));
                }
                (FieldLayout::Tail { .. }, _) => {}
            }
        }
        if let Some((offset, used)) = layout.partial_bits_byte() {
            block.add_statement(Check::new(format!("check_padding(p[{offset}], {used})")));
        }
        if !is_fixed {
            block.add_semi(format!(
                "EntryReader entries(bytes.subspan({}), {})",
                layout.ends_offset(),
                layout.ends_count() + 1
            ));
            for member in members {
                if !matches!(member.layout, FieldLayout::Tail { .. }) {
                    continue;
                }
                let ident: &str = member.ident.as_str();
                block.add_statement(Check::new(match member.presence {
                    FieldPresence::Required => {
                        format!("entries.read<{}>(value.{ident}{arg})", member.codec)
                    }
                    FieldPresence::Bit { offset, bit } => format!(
                        "entries.read_slot<{}>(value.{ident}, {}{arg})",
                        member.codec,
                        self.bit_test(offset, bit)
                    ),
                    FieldPresence::Zero | FieldPresence::Empty => {
                        format!("entries.read<{}>(value.{ident}{arg})", member.slot_codec)
                    }
                }));
            }
        }
        block.with_semi("return Error::None")
    }

    /// Gets the body of the function that checks the bytes of a struct, as reading them does.
    ///
    /// # Note
    /// - A fixed-size struct is checked at the pointer `p`, and any other in its `bytes`.
    fn struct_validate(
        &self,
        layout: &StructLayout,
        members: &[StructMember<'_>],
        levels: CodecLevels,
    ) -> Block {
        let arg: &str = levels.arg();
        let is_fixed: bool = layout.is_fixed_size();
        let mut checks: Block = Block::default();
        for member in members {
            if let Some(check) = self.header_check(member, levels) {
                checks.add_statement(check);
            }
        }
        if let Some((offset, used)) = layout.partial_bits_byte() {
            checks.add_statement(Check::new(format!("check_padding(p[{offset}], {used})")));
        }
        if !is_fixed {
            checks.add_semi(format!(
                "EntryReader entries(bytes.subspan({}), {})",
                layout.ends_offset(),
                layout.ends_count() + 1
            ));
            for member in members {
                if matches!(member.layout, FieldLayout::Tail { .. }) {
                    checks.add_statement(Check::new(match member.presence {
                        FieldPresence::Required => {
                            format!("check_entry<{}>(entries{arg})", member.codec)
                        }
                        FieldPresence::Bit { offset, bit } => format!(
                            "check_entry_slot<{}>(entries, {}{arg})",
                            member.codec,
                            self.bit_test(offset, bit)
                        ),
                        FieldPresence::Zero | FieldPresence::Empty => {
                            format!("check_entry<{}>(entries{arg})", member.slot_codec)
                        }
                    }));
                }
            }
        }
        let mut block: Block = levels.enter();
        if !is_fixed && layout.size() > 0 {
            block.add_statement(Check::new(format!(
                "check_header(bytes, {})",
                layout.size()
            )));
        }
        if !is_fixed && uses(checks.to_code().as_str(), "p") {
            block.add_semi("const std::uint8_t* p = bytes.data()");
        }
        block.with_statement(checks).with_semi("return Error::None")
    }

    /// Gets the check of the `member` in the header of a struct with the `levels`, if it has one.
    fn header_check(&self, member: &StructMember<'_>, levels: CodecLevels) -> Option<Check> {
        let arg: &str = levels.arg();
        match (member.layout, member.presence) {
            (FieldLayout::Bytes { offset, .. }, presence) => {
                let at: String = self.at("p", offset);
                Some(Check::new(match presence {
                    FieldPresence::Required => {
                        format!("check_fixed<{}>({at}{arg})", member.codec)
                    }
                    FieldPresence::Bit { offset, bit } => format!(
                        "check_fixed_slot<{}>({at}, {}{arg})",
                        member.codec,
                        self.bit_test(offset, bit)
                    ),
                    FieldPresence::Zero | FieldPresence::Empty => {
                        format!("check_fixed<{}>({at}{arg})", member.slot_codec)
                    }
                }))
            }
            (FieldLayout::Bit { offset, bit }, FieldPresence::Bit { offset: o, bit: b }) => {
                Some(Check::new(format!(
                    "check_bit_slot({}, {})",
                    self.bit_test(o, b),
                    self.bit_test(offset, bit)
                )))
            }
            (FieldLayout::Bit { .. } | FieldLayout::Tail { .. }, _) => None,
        }
    }

    /// Gets the expression of the `pointer` at the `offset`. (ex: `out + 4`)
    pub(super) fn at(&self, pointer: &str, offset: usize) -> String {
        if offset == 0 {
            pointer.to_string()
        } else {
            format!("{pointer} + {offset}")
        }
    }

    /// Gets the test of the `bit` of the byte at the `offset` of `p`.
    pub(super) fn bit_test(&self, offset: usize, bit: u8) -> String {
        format!("(p[{offset}] & {}) != 0", 1 << bit)
    }
}

impl CppGenerator {
    //! Struct JSON

    /// Gets the body of the `write_json` function of a struct.
    ///
    /// # Note
    /// - The fields are in their declared order, and an absent optional field is left out.
    /// - The first field written has no comma before it, which is known unless it is optional.
    fn struct_write_json(&self, members: &[StructMember<'_>]) -> Block {
        let mut block: Block = Block::default().with_semi("out.put('{')");
        let is_first_optional: bool = members
            .first()
            .is_some_and(|member: &StructMember<'_>| member.presence.is_optional());
        if is_first_optional {
            block.add_semi("bool first = true");
        }
        let mut is_after_required: bool = false;
        for member in members {
            let ident: &str = member.ident.as_str();
            let mut field: Block = Block::default();
            if is_after_required {
                field.add_semi("out.put(',')");
            } else if is_first_optional {
                field.add_semi("out.comma(first)");
            }
            field.add_semi(format!("out.key(\"{}\")", member.name));
            if member.presence.is_optional() {
                field.add_statement(Check::new(format!(
                    "{}::write_json(out, *value.{ident})",
                    member.codec
                )));
                block.add_literal(format!("if (value.{ident}) {{"));
                block.add_statement(Indented::new(field));
                block.add_literal("}");
            } else {
                field.add_statement(Check::new(format!(
                    "{}::write_json(out, value.{ident})",
                    member.codec
                )));
                block.add_statement(field);
                is_after_required = true;
            }
        }
        block.add_semi("out.put('}')");
        block.with_semi("return Error::None")
    }

    /// Gets the body of the `read_json` function of a struct.
    ///
    /// # Note
    /// - A struct is an object of its fields, or an array of them in declaration order.
    /// - A field the struct doesn't have is skipped.
    /// - A field that isn't optional must be there once.
    fn struct_read_json(&self, members: &[StructMember<'_>], levels: CodecLevels) -> Block {
        let arg: &str = levels.arg();
        let mut block: Block = levels
            .enter()
            .with_literal("if (in.peek() == '[') {")
            .with_statement(Indented::new(self.struct_read_json_array(members, levels)))
            .with_literal("}");
        let required: usize = members
            .iter()
            .filter(|member: &&StructMember<'_>| !member.presence.is_optional())
            .count();
        let mut req_index: usize = 0;
        let mut opt_index: usize = required;
        let mut keys: Block = Block::default();
        for member in members {
            let ident: &str = member.ident.as_str();
            keys.add_literal(format!("if (key == \"{}\") {{", member.name));
            if member.presence.is_optional() {
                block.add_semi(format!("value.{ident}.reset()"));
                keys.add_semi(format!(
                    "    return read_json_slot<{}>(in, value.{ident}, seen[{opt_index}]{arg})",
                    member.codec
                ));
                opt_index += 1;
            } else {
                keys.add_semi(format!(
                    "    return read_json_field<{}>(in, value.{ident}, seen[{req_index}]{arg})",
                    member.codec
                ));
                req_index += 1;
            }
            keys.add_literal("}");
        }
        keys.add_semi("return in.skip()");
        if members.is_empty() {
            return block.with_statement(
                LambdaCall::new("return read_object(in, ", keys)
                    .with_param("std::string_view", "key"),
            );
        }
        block.add_semi(format!("std::array<bool, {}> seen = {{}}", members.len()));
        if required == 0 {
            return block.with_statement(
                LambdaCall::new("return read_object(in, ", keys)
                    .with_param("std::string_view", "key"),
            );
        }
        block.add_statement(
            LambdaCall::new("const Error error = read_object(in, ", keys)
                .with_param("std::string_view", "key"),
        );
        block.add_literal("if (error != Error::None) {");
        block.add_semi("    return error");
        block.add_literal("}");
        block.with_semi(format!("return check_seen<{required}>(seen)"))
    }

    /// Gets the statements that read the JSON array of the fields of a struct.
    fn struct_read_json_array(&self, members: &[StructMember<'_>], levels: CodecLevels) -> Block {
        let arg: &str = levels.arg();
        let mut block: Block = Block::default().with_semi("FieldsReader fields(in)");
        for member in members {
            block.add_semi(format!(
                "fields.read<{}>(value.{}{arg})",
                member.slot_codec, member.ident
            ));
        }
        block.with_semi("return fields.finish()")
    }
}
