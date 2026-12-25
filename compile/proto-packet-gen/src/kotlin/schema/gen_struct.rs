use crate::jvm::{CodecConstants, Form, JvmField, JvmFile, JvmNames, JvmTypes};
use crate::kotlin::{KotlinGenerator, Locals, StoredField, ValueKind};
use crate::{Docs, FieldLayout, FieldPresence, GenError, StructBit, StructLayout};
use code_gen::kotlin::{
    Class, Function, IfStatement, Object, Var, VarInit, WhenCase, WhenStatement, WhileLoop,
    WithCompanion, WithExpression, WithFunctions, WithProperties, WithSupertypes,
};
use code_gen::{Block, WithStatements};
use proto_packet_tree::{ModPath, Struct, StructField, TypeDec, TypeTag};

impl KotlinGenerator {
    //! Struct

    /// Generates the class of the `structure`.
    pub(crate) fn gen_struct(
        &self,
        file: &JvmFile<'_>,
        mod_path: &ModPath,
        type_dec: &TypeDec,
        structure: &Struct,
    ) -> Result<Class, GenError> {
        let locals: Locals = Locals::new(file);
        let constants: CodecConstants = CodecConstants::default();
        let layout: StructLayout = StructLayout::new(file.context().layout(), structure);
        let kotlin_fields: Vec<JvmField<'_>> =
            self.struct_fields(file.context(), mod_path, structure)?;
        let fields: Vec<StoredField<'_>> = kotlin_fields
            .into_iter()
            .zip(structure.fields())
            .map(|(field, schema_field): (JvmField<'_>, &StructField)| {
                let hint: String = self.field_hint(field.name.as_str());
                StoredField {
                    kind: self.value_kind(file, &constants, hint.as_str(), field.type_tag),
                    field,
                    docs: Docs::of_member(schema_field),
                }
            })
            .collect();
        let laid: Vec<(&StoredField<'_>, FieldLayout, FieldPresence)> = fields
            .iter()
            .enumerate()
            .map(|(index, field): (usize, &StoredField<'_>)| {
                (field, layout.fields()[index], layout.presences()[index])
            })
            .collect();

        let name: &str = file.type_name();
        let mut class: Class = self
            .gen_fields_class(file, &constants, &fields, None, "struct")
            .with_supertype(file.rt("Packet"))
            .with_supertype(format!("{}<{name}>", file.kt("Comparable")))
            .with_supertype(self.form_name(file, type_dec, Form::View));
        class.add_function(self.gen_struct_encode(file, &locals, &layout, &laid));
        class.add_function(self.gen_fields_write_json(file, &locals, &fields, None));
        class.add_function(self.gen_struct_compare(file, &locals, &fields));
        class.add_function(self.gen_equals(
            file,
            &locals,
            name,
            self.field_equal_checks(file, &locals, &fields),
        ));
        class.add_function(self.gen_hash_code(file, &locals, self.field_hashes(&fields)));
        class.add_function(self.gen_to_string(
            file,
            &locals,
            name,
            self.field_text_parts(file, &locals, &fields),
        ));

        let has_marker: bool = self.has_marker(&fields, false);
        let size: String = if layout.is_fixed_size() {
            layout.size().to_string()
        } else {
            format!("{}.VARIABLE", file.rt("codec.Codec"))
        };
        let mut companion: Object = Object::default().with_property(self.gen_codec_property(
            file,
            file.rt("codec.Codec").as_str(),
            format!(
                "{}.struct({size}, ::decode, {}, ::readJson)",
                file.rt("codec.Named"),
                self.validator(file, type_dec)
            ),
        ));
        let decode_all: Function = self.gen_decode_all(file, &locals);
        let decode: Function = self.gen_struct_decode(file, &locals, &layout, &laid, has_marker);
        let from_json: Function = self.gen_from_json(file, &locals);
        let read_json: Function = self.gen_struct_read_json(file, &locals, &fields, has_marker);
        for property in self.gen_codec_constants(&constants) {
            companion.add_property(property);
        }
        companion.add_function(decode_all);
        companion.add_function(decode);
        companion.add_function(from_json);
        companion.add_function(read_json);
        class.set_companion(companion);

        let has_deprecated: bool = fields
            .iter()
            .any(|field: &StoredField| field.docs.is_deprecated());
        self.add_type_docs(file, &mut class, type_dec, has_deprecated);
        Ok(class)
    }
}

impl KotlinGenerator {
    //! Struct: Encoding

    /// Gets the offset expression of the `offset` from the `start`.
    pub(crate) fn offset(&self, start: &str, offset: usize) -> String {
        if offset == 0 {
            start.to_string()
        } else {
            format!("{start} + {offset}")
        }
    }

    /// Generates the `encodeTo` function of a struct.
    pub(crate) fn gen_struct_encode(
        &self,
        file: &JvmFile<'_>,
        locals: &Locals,
        layout: &StructLayout,
        fields: &[(&StoredField, FieldLayout, FieldPresence)],
    ) -> Function {
        let writer: &str = locals.writer.as_str();
        let mut function: Function = self
            .gen_encode_signature(file, locals)
            .with_literal(format!("{writer}.enter()"));
        for (field, field_layout, presence) in fields {
            let FieldLayout::Bytes { size, .. } = field_layout else {
                continue;
            };
            let stored: String = field.stored("this");
            let encode: String = self.encode_value(&field.kind, stored.as_str(), writer);
            match presence {
                FieldPresence::Zero => {
                    function.add_literal(format!("{writer}.writeShort({stored}?.tagNumber() ?: 0)"))
                }
                FieldPresence::Bit { .. } => function.add_statement(
                    IfStatement::from(field.is_present("this"))
                        .with_success_statements(Block::default().with_literal(encode))
                        .with_else_statements(
                            Block::default().with_literal(format!("{writer}.writeZeros({size})")),
                        ),
                ),
                _ => function.add_literal(encode),
            }
        }
        for bits in layout.bits() {
            let mut terms: Vec<String> = bits
                .into_iter()
                .map(|bit: StructBit| self.bit_term(fields[bit.field()].0, bit))
                .collect();
            let byte: String = if terms.len() == 1 {
                terms.remove(0)
            } else {
                terms
                    .iter()
                    .map(|term: &String| format!("({term})"))
                    .collect::<Vec<String>>()
                    .join(" or ")
            };
            function.add_literal(format!("{writer}.writeByte({byte})"));
        }
        let tail: Vec<&StoredField> = fields
            .iter()
            .filter(|(_, field_layout, _)| matches!(field_layout, FieldLayout::Tail { .. }))
            .map(|(field, _, _)| *field)
            .collect();
        let ends: &str = locals.ends.as_str();
        if layout.ends_count() > 0 {
            function.add_statement(VarInit::from((
                Var::from((ends, file.kt("Int"))),
                format!("{writer}.reserve({})", 4 * layout.ends_count()),
            )));
        }
        for (index, field) in tail.into_iter().enumerate() {
            if index > 0 {
                function.add_literal(format!("{writer}.setEnd({ends}, {})", index - 1));
            }
            let stored: String = field.stored("this");
            let encode: String = self.encode_value(&field.kind, stored.as_str(), writer);
            if field.is_optional() {
                function.add_statement(
                    IfStatement::from(field.is_present("this"))
                        .with_success_statements(Block::default().with_literal(encode)),
                );
            } else {
                function.add_literal(encode);
            }
        }
        function.with_literal(format!("{writer}.exit()"))
    }

    /// Gets the term of the `bit` of the `field`, in its byte of the bits.
    fn bit_term(&self, field: &StoredField, bit: StructBit) -> String {
        let value: String = if bit.is_presence() {
            field.is_present("this")
        } else if field.is_optional() {
            format!("{} == true", field.stored("this"))
        } else {
            field.stored("this")
        };
        format!("if ({value}) {} else 0", 1 << bit.bit())
    }
}

impl KotlinGenerator {
    //! Struct: Decoding

    /// Generates the static `decode` function of a struct.
    fn gen_struct_decode(
        &self,
        file: &JvmFile<'_>,
        locals: &Locals,
        layout: &StructLayout,
        fields: &[(&StoredField, FieldLayout, FieldPresence)],
        has_marker: bool,
    ) -> Function {
        let bytes: &str = locals.bytes.as_str();
        let start: &str = locals.start.as_str();
        let end: &str = locals.end.as_str();
        let below: String = locals.below();
        let read: String = file.rt("codec.Read");
        let check_size: &str = if layout.is_fixed_size() {
            "checkSize"
        } else {
            "checkMinSize"
        };
        let mut function: Function = self
            .gen_decode_signature(file, locals)
            .with_literal(format!("{read}.checkLevels({})", locals.levels))
            .with_literal(format!(
                "{read}.{check_size}({start}, {end}, {})",
                layout.size()
            ));
        let bit = |offset: usize, bit: u8| -> String {
            format!("{read}.bit({bytes}, {}, {bit})", self.offset(start, offset))
        };
        for (field, field_layout, presence) in fields {
            let local: String =
                locals.field_local(self, field.name(), &locals.struct_decode_locals());
            let var: Var = Var::from((local.as_str(), self.property_type(file, field)));
            match (field_layout, presence) {
                (FieldLayout::Bytes { offset, size }, presence) => {
                    let at: String = self.offset(start, *offset);
                    let until: String = self.offset(start, offset + size);
                    let decode: String = self.decode_value(
                        file,
                        &field.kind,
                        [bytes, at.as_str(), until.as_str(), below.as_str()],
                    );
                    match presence {
                        FieldPresence::Required => {
                            function.add_statement(VarInit::from((var, decode)));
                        }
                        FieldPresence::Zero => function.add_statement(VarInit::from((
                            var,
                            format!(
                                "if ({read}.u16({bytes}, {at}).toInt() != 0) {decode} else null"
                            ),
                        ))),
                        FieldPresence::Bit { offset: o, bit: b } => {
                            let absent: String =
                                format!("{read}.checkAbsent({bytes}, {at}, {size})");
                            function.add_statement(VarInit::from((
                                var,
                                self.if_present(bit(*o, *b), decode, absent),
                            )));
                        }
                        FieldPresence::Empty => unreachable!("a variant is never fixed-size"),
                    }
                }
                (FieldLayout::Bit { offset, bit: b }, FieldPresence::Bit { offset: o, bit: p }) => {
                    let absent: String = format!(
                        "{read}.checkAbsentBit({bytes}, {}, {b})",
                        self.offset(start, *offset)
                    );
                    function.add_statement(VarInit::from((
                        var,
                        self.if_present(bit(*o, *p), bit(*offset, *b), absent),
                    )));
                }
                (FieldLayout::Bit { offset, bit: b }, _) => {
                    function.add_statement(VarInit::from((var, bit(*offset, *b))));
                }
                (FieldLayout::Tail { .. }, _) => {}
            }
        }
        if let Some((offset, used)) = layout.partial_bits_byte() {
            function.add_literal(format!(
                "{read}.checkBitPadding({bytes}, {}, {used})",
                self.offset(start, offset)
            ));
        }
        self.add_struct_tail_decode(file, locals, layout, fields, &mut function);
        let args: Vec<String> = fields
            .iter()
            .map(|(field, _, _)| {
                locals.field_local(self, field.name(), &locals.struct_decode_locals())
            })
            .collect();
        function.with_literal(format!(
            "return {}({})",
            file.type_name(),
            self.constructor_args(file, args, has_marker)
        ))
    }

    /// Gets the arguments of the primary constructor of the stored `values`.
    ///
    /// # Note
    /// - A private primary constructor takes a marker after the values.
    pub(crate) fn constructor_args(
        &self,
        file: &JvmFile<'_>,
        values: Vec<String>,
        has_marker: bool,
    ) -> String {
        let mut values: Vec<String> = values;
        if has_marker {
            values.push(file.kt("Unit"));
        }
        values.join(", ")
    }

    /// Adds the statements that decode the tail fields of a struct to the `function`.
    fn add_struct_tail_decode(
        &self,
        file: &JvmFile<'_>,
        locals: &Locals,
        layout: &StructLayout,
        fields: &[(&StoredField, FieldLayout, FieldPresence)],
        function: &mut Function,
    ) {
        let bytes: &str = locals.bytes.as_str();
        let start: &str = locals.start.as_str();
        let end: &str = locals.end.as_str();
        let below: String = locals.below();
        let read: String = file.rt("codec.Read");
        let ends: &str = locals.ends.as_str();
        let entry_start: &str = locals.entry_start.as_str();
        let entry_end: &str = locals.entry_end.as_str();
        let int: String = file.kt("Int");
        let tail: Vec<(&StoredField, FieldPresence)> = fields
            .iter()
            .filter(|(_, field_layout, _)| matches!(field_layout, FieldLayout::Tail { .. }))
            .map(|(field, _, presence)| (*field, *presence))
            .collect();
        if tail.is_empty() {
            return;
        }
        let is_mutable: bool = tail.len() > 1;
        let count: usize = layout.ends_count();
        let first_start: String = if count > 0 {
            function.add_statement(VarInit::from((
                Var::from((ends, int.as_str())),
                self.offset(start, layout.ends_offset()),
            )));
            format!("{ends} + {}", 4 * count)
        } else {
            self.offset(start, layout.ends_offset())
        };
        function.add_statement(self.local_init(entry_start, int.as_str(), first_start, is_mutable));
        for (index, (field, presence)) in tail.into_iter().enumerate() {
            let entry_end_value: String = if index < count {
                format!("{read}.end({bytes}, {ends}, {index}, {entry_start}, {end})")
            } else {
                end.to_string()
            };
            if index == 0 {
                function.add_statement(self.local_init(
                    entry_end,
                    int.as_str(),
                    entry_end_value,
                    is_mutable,
                ));
            } else {
                function.add_literal(format!("{entry_start} = {entry_end}"));
                function.add_literal(format!("{entry_end} = {entry_end_value}"));
            }
            let local: String =
                locals.field_local(self, field.name(), &locals.struct_decode_locals());
            let var: Var = Var::from((local.as_str(), self.property_type(file, field)));
            let decode: String = self.decode_value(
                file,
                &field.kind,
                [bytes, entry_start, entry_end, below.as_str()],
            );
            match presence {
                FieldPresence::Required => function.add_statement(VarInit::from((var, decode))),
                FieldPresence::Bit { offset, bit } => {
                    let present: String =
                        format!("{read}.bit({bytes}, {}, {bit})", self.offset(start, offset));
                    let absent: String =
                        format!("{read}.checkAbsentEntry({entry_start}, {entry_end})");
                    function.add_statement(VarInit::from((
                        var,
                        self.if_present(present, decode, absent),
                    )));
                }
                FieldPresence::Empty => function.add_statement(VarInit::from((
                    var,
                    format!("if ({entry_start} != {entry_end}) {decode} else null"),
                ))),
                FieldPresence::Zero => unreachable!("an enum is never in the tail"),
            }
        }
    }

    /// Gets the expression of the `value` if the `present` check passes, or else of `null`.
    ///
    /// # Note
    /// - The `absent` statement checks the bytes of an absent value.
    fn if_present(&self, present: String, value: String, absent: String) -> String {
        format!("if ({present}) {value} else {{ {absent}; null }}")
    }

    /// Creates the declaration of the local `name` of the `kotlin_type` with the `value`.
    pub(crate) fn local_init(
        &self,
        name: &str,
        kotlin_type: &str,
        value: String,
        is_mutable: bool,
    ) -> VarInit {
        let init: VarInit = VarInit::from((Var::from((name, kotlin_type)), value));
        if is_mutable {
            init.with_mutable()
        } else {
            init
        }
    }
}

impl KotlinGenerator {
    //! Struct: JSON

    /// Generates the `writeJson` function of a struct or a message.
    pub(crate) fn gen_fields_write_json(
        &self,
        file: &JvmFile<'_>,
        locals: &Locals,
        fields: &[StoredField],
        extra: Option<String>,
    ) -> Function {
        let writer: &str = locals.writer.as_str();
        let mut function: Function = self
            .gen_write_json_signature(file, locals)
            .with_literal(format!("{writer}.beginObject()"));
        for field in fields {
            let stored: String = field.stored("this");
            let name: String = format!("{writer}.name(\"{}\")", field.field.schema_name);
            let write: String =
                self.write_json_value(file, &field.kind, field.type_tag(), stored.as_str(), writer);
            if field.is_optional() {
                function.add_statement(
                    IfStatement::from(field.is_present("this")).with_success_statements(
                        Block::default().with_literal(name).with_literal(write),
                    ),
                );
            } else {
                function.add_literal(name);
                function.add_literal(write);
            }
        }
        if let Some(extra) = extra {
            function.add_literal(extra);
        }
        function.with_literal(format!("{writer}.endObject()"))
    }

    /// Gets the statements that read the JSON value of the `field` to its `local`.
    ///
    /// # Note
    /// - A `null` is an absent value, unless the type of a value is optional.
    /// - A field read before is an error, even if it was `null`.
    pub(crate) fn gen_field_json_case(
        &self,
        file: &JvmFile<'_>,
        locals: &Locals,
        field: &StoredField,
        local: &str,
        mask: &str,
        bit: usize,
    ) -> WhenCase {
        let reader: &str = locals.reader.as_str();
        let json: String = file.rt("codec.Json");
        let read: String = self.read_json_value(file, &field.kind, field.type_tag(), reader);
        let mark: String = format!(
            "{mask} = {json}.seen({reader}, {}, {mask}, 1L shl {bit})",
            locals.name
        );
        let case: WhenCase =
            WhenCase::from(format!("\"{}\"", field.field.schema_name)).with_literal(mark);
        if !field.is_optional() || matches!(field.type_tag(), TypeTag::Option { .. }) {
            return case.with_literal(format!("{local} = {read}"));
        }
        case.with_statement(
            IfStatement::from(format!(
                "{reader}.peek() == {}.Token.NULL",
                file.rt("json.JsonReader")
            ))
            .with_success_statements(Block::default().with_literal(format!("{reader}.nextNull()")))
            .with_else_statements(Block::default().with_literal(format!("{local} = {read}"))),
        )
    }

    /// Gets the statements that read the JSON array of a struct's `fields` to their `locals`.
    ///
    /// # Note
    /// - The array has an element for each field, in the order they are declared.
    /// - A `null` is an absent value, unless the type of a value is optional.
    fn gen_struct_read_json_array(
        &self,
        file: &JvmFile<'_>,
        locals: &Locals,
        fields: &[StoredField],
        local_names: &[String],
    ) -> Block {
        let reader: &str = locals.reader.as_str();
        let mut block: Block = Block::default().with_literal(format!("{reader}.beginArray()"));
        for (field, local) in fields.iter().zip(local_names) {
            block.add_literal(format!(
                "{}.element({reader}, \"{}\")",
                file.rt("codec.Json"),
                field.field.schema_name
            ));
            let read: String = self.read_json_value(file, &field.kind, field.type_tag(), reader);
            let set: String = format!("{local} = {read}");
            if !field.is_optional() {
                block.add_literal(set);
                continue;
            }
            if let (ValueKind::Codec(codec), TypeTag::Option { .. }) =
                (&field.kind, field.type_tag())
            {
                block.add_literal(format!(
                    "{local} = {}.option({codec}).readJson({reader}).orElse(null)",
                    file.rt("codec.Containers")
                ));
                continue;
            }
            block.add_statement(
                IfStatement::from(format!(
                    "{reader}.peek() == {}.Token.NULL",
                    file.rt("json.JsonReader")
                ))
                .with_success_statements(
                    Block::default().with_literal(format!("{reader}.nextNull()")),
                )
                .with_else_statements(Block::default().with_literal(set)),
            );
        }
        block.with_literal(format!("{reader}.endArray()"))
    }

    /// Generates the static `readJson` function of a struct.
    ///
    /// # Note
    /// - A struct is read from a JSON object by field name, or from a JSON array of its fields.
    fn gen_struct_read_json(
        &self,
        file: &JvmFile<'_>,
        locals: &Locals,
        fields: &[StoredField],
        has_marker: bool,
    ) -> Function {
        let reader: &str = locals.reader.as_str();
        let name: &str = locals.name.as_str();
        let json: String = file.rt("codec.Json");
        let mut function: Function = self
            .gen_read_json_signature(file, locals)
            .with_literal(format!("{reader}.enter()"));
        let seen_names: Vec<String> = (0..fields.len().div_ceil(64))
            .map(|mask: usize| file.local(format!("seen{mask}").as_str()))
            .collect();
        let mut taken: Vec<&String> = locals.read_json_locals().to_vec();
        taken.extend(seen_names.iter());
        let local_names: Vec<String> = fields
            .iter()
            .map(|field: &StoredField| locals.field_local(self, field.name(), &taken))
            .collect();
        let mut when: WhenStatement = WhenStatement::from(name);
        for (index, (field, local)) in fields.iter().zip(&local_names).enumerate() {
            let kotlin_type: String = self.ref_type(file, field.type_tag());
            function.add_statement(
                VarInit::from((
                    Var::from((local.as_str(), format!("{kotlin_type}?"))),
                    "null",
                ))
                .with_mutable(),
            );
            when.add_when_case(self.gen_field_json_case(
                file,
                locals,
                field,
                local.as_str(),
                seen_names[index / 64].as_str(),
                index % 64,
            ));
        }
        when.add_when_case(WhenCase::from("else").with_expression(format!("{reader}.skipValue()")));
        let mut loop_: WhileLoop = WhileLoop::from(format!("{reader}.hasNext()"));
        if fields.is_empty() {
            loop_.add_literal(format!("{reader}.nextName()"));
            loop_.add_literal(format!("{reader}.skipValue()"));
        } else {
            loop_.add_statement(VarInit::from((
                Var::from((name, file.kt("String"))),
                format!("{reader}.nextName()"),
            )));
            loop_.add_statement(when);
        }
        let mut object: Block = Block::default().with_literal(format!("{reader}.beginObject()"));
        for seen_name in &seen_names {
            object.add_statement(
                VarInit::from((Var::from((seen_name.as_str(), file.kt("Long"))), "0L"))
                    .with_mutable(),
            );
        }
        object = object
            .with_statement(loop_)
            .with_literal(format!("{reader}.endObject()"));
        function.add_statement(
            IfStatement::from(format!(
                "{reader}.peek() == {}.Token.BEGIN_ARRAY",
                file.rt("json.JsonReader")
            ))
            .with_success_statements(self.gen_struct_read_json_array(
                file,
                locals,
                fields,
                &local_names,
            ))
            .with_else_statements(object),
        );
        for (field, local) in fields.iter().zip(&local_names) {
            if !field.is_optional() {
                function.add_statement(
                    IfStatement::from(format!("{local} == null")).with_success_statements(
                        Block::default().with_literal(format!(
                            "throw {json}.missingField({reader}, \"{}\")",
                            field.field.schema_name
                        )),
                    ),
                );
            }
        }
        function
            .with_literal(format!("{reader}.exit()"))
            .with_literal(format!(
                "return {}({})",
                file.type_name(),
                self.constructor_args(file, local_names, has_marker)
            ))
    }
}

impl KotlinGenerator {
    //! Struct: Order

    /// Generates the `compareTo` function of a struct, which compares its fields in order.
    ///
    /// # Note
    /// - An absent value is before a present one.
    fn gen_struct_compare(
        &self,
        file: &JvmFile<'_>,
        locals: &Locals,
        fields: &[StoredField],
    ) -> Function {
        let other: &str = locals.other.as_str();
        let order: &str = locals.order.as_str();
        let int: String = file.kt("Int");
        let mut function: Function = self.gen_override(
            "compareTo",
            vec![Var::from((other, file.type_name()))],
            int.clone(),
        );
        if fields.is_empty() {
            return function.with_expression("0");
        }
        for (index, field) in fields.iter().enumerate() {
            let a: String = field.stored("this");
            let b: String = field.stored(other);
            let compare: String =
                self.compare_values(file, &field.kind, field.type_tag(), a.as_str(), b.as_str());
            let compare: String = if field.is_optional() {
                format!(
                    "if ({a} == null || {b} == null) ({a} != null).compareTo({b} != null) else \
                     {compare}"
                )
            } else {
                compare
            };
            if index == 0 {
                function.add_statement(
                    VarInit::from((Var::from((order, int.as_str())), compare)).with_mutable(),
                );
            } else {
                function.add_literal(format!("{order} = {compare}"));
            }
            function.add_statement(
                IfStatement::from(format!("{order} != 0")).with_success_statements(
                    Block::default().with_literal(format!("return {order}")),
                ),
            );
        }
        function.with_literal("return 0")
    }
}
