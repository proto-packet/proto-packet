use crate::cpp::{
    Check, CppGenerator, FunctionDef, Indented, LambdaCall, ProjectContext, Specialization,
    TypeCode,
};
use crate::{FieldLayout, FieldPresence, StructBit, StructLayout};
use code_gen::cpp::{Access, Class, Field, WithAccess, WithComments};
use code_gen::{Block, Statement, WithStatements};
use proto_packet_tree::{
    QualifiedNameRef, Struct, StructField, TypeDec, WithFieldName, WithTypeTag,
};

/// A field of a struct, with what its code needs.
struct StructMember<'a> {
    /// The C++ identifier.
    ident: String,

    /// The name in the schema, which is its name in JSON.
    name: &'a str,

    /// The codec of its value, without its outer option.
    codec: String,

    /// The codec of its optional value, with its outer option.
    slot_codec: String,

    /// The layout.
    layout: FieldLayout,

    /// How it tells that it is present.
    presence: FieldPresence,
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
            .with_body(self.struct_codec_body(cpp_type.as_str(), layout.is_fixed_size()));
        let operators: Vec<Box<dyn Statement>> = vec![
            Box::new(self.equal_operator(cpp_name, self.struct_equal(&members))),
            Box::new(self.compare_operator(cpp_name, self.struct_compare(&members))),
        ];
        let functions: Vec<Box<dyn Statement>> =
            self.struct_functions(cpp_type.as_str(), &layout, &members);
        TypeCode {
            native: self.spaced(native),
            codec,
            operators: self.spaced(operators),
            functions: self.spaced(functions),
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
                let is_boxed: bool = cx
                    .layout()
                    .is_held_boxed(field.is_boxed(), field.type_tag());
                let base: String = self.codec(cx, field.base_type_tag());
                StructMember {
                    ident: self.field_ident(field),
                    name: field.field_name().value(),
                    codec: if is_boxed {
                        format!("Boxed<{base}>")
                    } else {
                        base
                    },
                    slot_codec: self.member_codec(cx, field.type_tag(), field.is_boxed()),
                    layout: layout.fields()[index],
                    presence: layout.presences()[index],
                }
            })
            .collect()
    }

    /// Gets the C++ struct of the `structure`.
    fn struct_class(&self, cx: &ProjectContext, type_dec: &TypeDec, structure: &Struct) -> Class {
        let mut class: Class = Class::from(Self::LANGUAGE.type_name(type_dec)).with_struct(true);
        for comment in self.type_docs(type_dec) {
            class.add_comment(comment);
        }
        for field in structure.fields() {
            let member_type: String = self.member_type(cx, field.type_tag(), field.is_boxed());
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

    /// Gets the body of the declaration of the codec of a struct with the `cpp_type`.
    fn struct_codec_body(&self, cpp_type: &str, is_fixed: bool) -> Block {
        Block::default()
            .with_semi(format!("using Value = {cpp_type}"))
            .with_empty_line()
            .with_statement(self.codec_function_decs(is_fixed))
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

    /// Gets the definitions of the functions of the codec of a struct.
    fn struct_functions(
        &self,
        cpp_type: &str,
        layout: &StructLayout,
        members: &[StructMember<'_>],
    ) -> Vec<Box<dyn Statement>> {
        let mut functions: Vec<FunctionDef> = vec![
            self.codec_function(cpp_type, "measure", self.struct_measure(layout, members)),
            self.codec_function(cpp_type, "write", self.struct_write(layout, members)),
        ];
        if layout.is_fixed_size() {
            functions.push(self.codec_function(
                cpp_type,
                "read_fixed",
                self.struct_read(layout, members),
            ));
            functions.push(self.codec_function(
                cpp_type,
                "read",
                Block::default().with_semi("return read_exact<Type>(bytes, value, levels)"),
            ));
        } else {
            functions.push(self.codec_function(
                cpp_type,
                "read",
                self.struct_read(layout, members),
            ));
        }
        functions.push(self.codec_function(
            cpp_type,
            "write_json",
            self.struct_write_json(members),
        ));
        functions.push(self.codec_function(cpp_type, "read_json", self.struct_read_json(members)));
        functions
            .into_iter()
            .map(|function: FunctionDef| Box::new(function) as Box<dyn Statement>)
            .collect()
    }

    /// Gets the body of the `measure` function of a struct.
    ///
    /// # Note
    /// - The size starts as the bits & the end list, & each field adds its own size.
    /// - A `bool` field is a bit, so it adds nothing.
    /// - A struct of only bits has the size of its layout.
    fn struct_measure(&self, layout: &StructLayout, members: &[StructMember<'_>]) -> Block {
        let mut block: Block = Block::default().with_statement(Check::new("enter_level(levels)"));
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
        block.add_semi(format!("std::size_t size = {}", layout.size() - byte_sizes));
        for member in members {
            if matches!(member.layout, FieldLayout::Bit { .. }) {
                continue;
            }
            let ident: &str = member.ident.as_str();
            block.add_statement(Check::new(match member.presence {
                FieldPresence::Required => {
                    format!("{}::measure(value.{ident}, size, levels)", member.codec)
                }
                FieldPresence::Bit { .. } => {
                    format!(
                        "measure_slot<{}>(value.{ident}, size, levels)",
                        member.codec
                    )
                }
                FieldPresence::Zero | FieldPresence::Empty => {
                    format!(
                        "{}::measure(value.{ident}, size, levels)",
                        member.slot_codec
                    )
                }
            }));
        }
        if !layout.is_fixed_size() {
            block.add_statement(Check::new("check_size(size)"));
        }
        block.add_semi("len += size");
        block.with_semi("return Error::None")
    }

    /// Gets the body of the `write` function of a struct.
    ///
    /// # Note
    /// - The fixed-size fields are written at their offsets, then the bits, then the tail.
    fn struct_write(&self, layout: &StructLayout, members: &[StructMember<'_>]) -> Block {
        let mut block: Block = Block::default();
        for member in members {
            if let FieldLayout::Bytes { offset, .. } = member.layout {
                let ident: &str = member.ident.as_str();
                let at: String = self.at("out", offset);
                block.add_semi(match member.presence {
                    FieldPresence::Required => {
                        format!("{}::write(value.{ident}, {at})", member.codec)
                    }
                    FieldPresence::Bit { .. } => {
                        format!("write_slot<{}>(value.{ident}, {at})", member.codec)
                    }
                    FieldPresence::Zero | FieldPresence::Empty => {
                        format!("{}::write(value.{ident}, {at})", member.slot_codec)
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
            let ident: &str = member.ident.as_str();
            block.add_semi(match member.presence {
                FieldPresence::Required => {
                    format!(
                        "entries.end({}::write(value.{ident}, entries.out()))",
                        member.codec
                    )
                }
                FieldPresence::Bit { .. } => format!(
                    "entries.end(write_slot<{}>(value.{ident}, entries.out()))",
                    member.codec
                ),
                FieldPresence::Zero | FieldPresence::Empty => format!(
                    "entries.end({}::write(value.{ident}, entries.out()))",
                    member.slot_codec
                ),
            });
        }
        block.with_semi("return entries.out()")
    }

    /// Gets the terms of each byte of the bits of a struct, which are or-ed together.
    ///
    /// # Note
    /// - A presence bit is set when its field is present.
    /// - The bit of a `bool` field is its value, & 0 when an optional one is absent.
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
    /// - A fixed-size struct is read at the pointer `p`, & any other from its `bytes`.
    /// - The unused bits of the last byte of the bits are zeros.
    fn struct_read(&self, layout: &StructLayout, members: &[StructMember<'_>]) -> Block {
        let mut block: Block = Block::default().with_statement(Check::new("enter_level(levels)"));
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
                        FieldPresence::Required => {
                            format!("{}::read_fixed({at}, value.{ident}, levels)", member.codec)
                        }
                        FieldPresence::Bit { offset, bit } => format!(
                            "read_fixed_slot<{}>({at}, value.{ident}, {}, levels)",
                            member.codec,
                            self.bit_test(offset, bit)
                        ),
                        FieldPresence::Zero | FieldPresence::Empty => format!(
                            "{}::read_fixed({at}, value.{ident}, levels)",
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
                        format!("entries.read<{}>(value.{ident}, levels)", member.codec)
                    }
                    FieldPresence::Bit { offset, bit } => format!(
                        "entries.read_slot<{}>(value.{ident}, {}, levels)",
                        member.codec,
                        self.bit_test(offset, bit)
                    ),
                    FieldPresence::Zero | FieldPresence::Empty => {
                        format!("entries.read<{}>(value.{ident}, levels)", member.slot_codec)
                    }
                }));
            }
        }
        block.with_semi("return Error::None")
    }

    /// Gets the expression of the `pointer` at the `offset`. (ex: `out + 4`)
    fn at(&self, pointer: &str, offset: usize) -> String {
        if offset == 0 {
            pointer.to_string()
        } else {
            format!("{pointer} + {offset}")
        }
    }

    /// Gets the test of the `bit` of the byte at the `offset` of `p`.
    fn bit_test(&self, offset: usize, bit: u8) -> String {
        format!("(p[{offset}] & {}) != 0", 1 << bit)
    }
}

impl CppGenerator {
    //! Struct JSON

    /// Gets the body of the `write_json` function of a struct.
    ///
    /// # Note
    /// - The fields are in their declared order, & an absent optional field is left out.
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
                block.add_statement(Indented(field));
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
    /// - A field the struct doesn't have is skipped.
    /// - A field that isn't optional must be there once.
    fn struct_read_json(&self, members: &[StructMember<'_>]) -> Block {
        let mut block: Block = Block::default().with_statement(Check::new("enter_level(levels)"));
        let mut required: usize = 0;
        let mut keys: Block = Block::default();
        for member in members {
            let ident: &str = member.ident.as_str();
            keys.add_literal(format!("if (key == \"{}\") {{", member.name));
            if member.presence.is_optional() {
                block.add_semi(format!("value.{ident}.reset()"));
                keys.add_semi(format!(
                    "    return read_json_slot<{}>(in, value.{ident}, levels)",
                    member.codec
                ));
            } else {
                keys.add_semi(format!(
                    "    return read_json_field<{}>(in, value.{ident}, seen[{required}], levels)",
                    member.codec
                ));
                required += 1;
            }
            keys.add_literal("}");
        }
        keys.add_semi("return in.skip()");
        if required == 0 {
            return block.with_statement(
                LambdaCall::new("return read_object(in, ", keys)
                    .with_param("std::string_view", "key"),
            );
        }
        block.add_semi(format!("std::array<bool, {required}> seen = {{}}"));
        block.add_statement(
            LambdaCall::new("const Error error = read_object(in, ", keys)
                .with_param("std::string_view", "key"),
        );
        block.add_literal("if (error != Error::None) {");
        block.add_semi("    return error");
        block.add_literal("}");
        block.with_semi("return check_seen(seen)")
    }
}
