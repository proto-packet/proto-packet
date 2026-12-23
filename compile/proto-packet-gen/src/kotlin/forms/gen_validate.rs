use crate::jvm::{CodecConstants, Form, JvmFile, JvmTypes};
use crate::kotlin::{
    KotlinGenerator, KotlinTime, LaidField, Locals, Primitive, StoredField, ValueKind,
};
use crate::{FieldLayout, FieldPresence, StructLayout};
use code_gen::kotlin::{
    Function, IfStatement, Signature, Var, VarInit, WhenCase, WhenStatement, WhileLoop,
    WithAnnotations, WithComments, WithExpression, WithVarParams,
};
use code_gen::{Block, WithStatements};
use proto_packet_tree::TypeTag;

impl KotlinGenerator {
    //! Values

    /// Gets the statement that checks the value of the `type_tag` in the `bytes`, if it needs one.
    ///
    /// # Note
    /// - A value of a known size is checked at the `start`, and the caller checks the size.
    /// - A codec that isn't a constant is added to the `constants`, named after the `hint`.
    pub(crate) fn validate_value(
        &self,
        file: &JvmFile<'_>,
        constants: &CodecConstants,
        hint: &str,
        type_tag: &TypeTag,
        slice: [&str; 4],
    ) -> Option<String> {
        let [bytes, start, end, levels]: [&str; 4] = slice;
        let read: String = file.rt("codec.Read");
        if let TypeTag::Named(name) = type_tag {
            return Some(if self.is_packet(file, type_tag) {
                format!(
                    "{}.validate({bytes}, {start}, {end}, {levels})",
                    file.form(name, Form::Ref)
                )
            } else {
                format!("{read}.enumTag({bytes}, {start})")
            });
        }
        match self.value_kind(file, constants, hint, type_tag) {
            ValueKind::Primitive(primitive) => {
                let read_function: &str = match primitive {
                    Primitive::Bool => "bool",
                    Primitive::F32 => "f32",
                    Primitive::F64 => "f64",
                    Primitive::Char => "character",
                    _ => return None,
                };
                Some(format!("{read}.{read_function}({bytes}, {start})"))
            }
            ValueKind::Time(KotlinTime::TimeOfDay) => {
                Some(format!("{read}.timeOfDay({bytes}, {start})"))
            }
            ValueKind::String => Some(format!("{read}.checkString({bytes}, {start}, {end})")),
            ValueKind::Time(_) | ValueKind::Uuid | ValueKind::Int128 => None,
            ValueKind::Enum(_) | ValueKind::Packet(_) => unreachable!("a named type is checked"),
            ValueKind::Codec(codec) => Some(format!(
                "{codec}.validate({bytes}, {start}, {end}, {levels})"
            )),
        }
    }

    /// Creates the static `validate` function of a ref.
    fn gen_validate_signature(&self, file: &JvmFile<'_>, locals: &Locals) -> Function {
        let int: String = file.kt("Int");
        self.gen_static(
            file,
            Signature::from("validate")
                .with_param(Var::from((locals.bytes.as_str(), file.kt("ByteArray"))))
                .with_param(Var::from((locals.start.as_str(), int.as_str())))
                .with_param(Var::from((locals.end.as_str(), int.as_str())))
                .with_param(Var::from((locals.levels.as_str(), int.as_str()))),
        )
        .with_comment(format!(
            " Checks the `{}` from the `{}` to the `{}` are an encoding of a value, without decoding \
             it.",
            locals.bytes, locals.start, locals.end
        ))
        .with_comment("")
        .with_comment(format!(
            " The `{}` are the levels left for the value.",
            locals.levels
        ))
        .with_comment("")
        .with_comment(" @throws DecodeException if the bytes are not an encoding of a value")
        .with_annotation(self.throws(file, "DecodeException"))
    }
}

impl KotlinGenerator {
    //! Structs

    /// Generates the static `validate` function of the ref of a struct.
    ///
    /// # Note
    /// - It accepts the bytes the `decode` function of the struct accepts.
    pub(crate) fn gen_struct_validate(
        &self,
        file: &JvmFile<'_>,
        locals: &Locals,
        constants: &CodecConstants,
        layout: &StructLayout,
        fields: &[LaidField],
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
            .gen_validate_signature(file, locals)
            .with_literal(format!("{read}.checkLevels({})", locals.levels))
            .with_literal(format!(
                "{read}.{check_size}({start}, {end}, {})",
                layout.size()
            ));
        let bit = |offset: usize, bit: u8| -> String {
            format!("{read}.bit({bytes}, {}, {bit})", self.offset(start, offset))
        };
        for field in fields {
            let hint: String = self.field_hint(field.stored.name());
            let type_tag: &TypeTag = field.stored.type_tag();
            match (field.layout, field.presence) {
                (FieldLayout::Bytes { offset, size }, presence) => {
                    let at: String = self.offset(start, offset);
                    let until: String = self.offset(start, offset + size);
                    let check: Option<String> = self.validate_value(
                        file,
                        constants,
                        hint.as_str(),
                        type_tag,
                        [bytes, at.as_str(), until.as_str(), below.as_str()],
                    );
                    match presence {
                        FieldPresence::Required => {
                            if let Some(check) = check {
                                function.add_literal(check);
                            }
                        }
                        FieldPresence::Zero => {}
                        FieldPresence::Bit { offset: o, bit: b } => {
                            let absent: String =
                                format!("{read}.checkAbsent({bytes}, {at}, {size})");
                            function.add_statement(self.check_present(bit(o, b), check, absent));
                        }
                        FieldPresence::Empty => unreachable!("a variant is never fixed-size"),
                    }
                }
                (FieldLayout::Bit { offset, bit: b }, FieldPresence::Bit { offset: o, bit: p }) => {
                    let absent: String = format!(
                        "{read}.checkAbsentBit({bytes}, {}, {b})",
                        self.offset(start, offset)
                    );
                    function.add_statement(self.check_present(bit(o, p), None, absent));
                }
                (FieldLayout::Bit { .. } | FieldLayout::Tail { .. }, _) => {}
            }
        }
        if let Some((offset, used)) = layout.partial_bits_byte() {
            function.add_literal(format!(
                "{read}.checkBitPadding({bytes}, {}, {used})",
                self.offset(start, offset)
            ));
        }
        self.add_struct_tail_validate(file, locals, constants, layout, fields, &mut function);
        function
    }

    /// Gets the statement that runs the `check` if `present`, and the `absent` check if not.
    fn check_present(&self, present: String, check: Option<String>, absent: String) -> IfStatement {
        match check {
            Some(check) => IfStatement::from(present)
                .with_success_statements(Block::default().with_literal(check))
                .with_else_statements(Block::default().with_literal(absent)),
            None => IfStatement::from(format!("!{present}"))
                .with_success_statements(Block::default().with_literal(absent)),
        }
    }

    /// Adds the statements that check the tail fields of a struct to the `function`.
    fn add_struct_tail_validate(
        &self,
        file: &JvmFile<'_>,
        locals: &Locals,
        constants: &CodecConstants,
        layout: &StructLayout,
        fields: &[LaidField],
        function: &mut Function,
    ) {
        let bytes: &str = locals.bytes.as_str();
        let start: &str = locals.start.as_str();
        let end: &str = locals.end.as_str();
        let below: String = locals.below();
        let read: String = file.rt("codec.Read");
        let int: String = file.kt("Int");
        let ends: &str = locals.ends.as_str();
        let entry_start: &str = locals.entry_start.as_str();
        let entry_end: &str = locals.entry_end.as_str();
        let tail: Vec<&LaidField> = fields
            .iter()
            .filter(|field: &&LaidField| matches!(field.layout, FieldLayout::Tail { .. }))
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
        for (index, field) in tail.into_iter().enumerate() {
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
            let hint: String = self.field_hint(field.stored.name());
            let check: Option<String> = self.validate_value(
                file,
                constants,
                hint.as_str(),
                field.stored.type_tag(),
                [bytes, entry_start, entry_end, below.as_str()],
            );
            let absent: String = format!("{read}.checkAbsentEntry({entry_start}, {entry_end})");
            match (field.presence, check) {
                (FieldPresence::Required, Some(check)) => function.add_literal(check),
                (FieldPresence::Required, None) => {}
                (FieldPresence::Bit { offset, bit }, check) => {
                    let present: String =
                        format!("{read}.bit({bytes}, {}, {bit})", self.offset(start, offset));
                    function.add_statement(self.check_present(present, check, absent));
                }
                (FieldPresence::Empty, Some(check)) => function.add_statement(
                    IfStatement::from(format!("{entry_start} != {entry_end}"))
                        .with_success_statements(Block::default().with_literal(check)),
                ),
                (FieldPresence::Empty, None) => {}
                (FieldPresence::Zero, _) => unreachable!("an enum is never in the tail"),
            }
        }
    }
}

impl KotlinGenerator {
    //! Messages and Variants

    /// Gets the statements that check a value of the `type_tag` in the `slice`.
    ///
    /// # Note
    /// - A value of a known size has its size checked first, like the decoder does.
    fn checked_value_statements(
        &self,
        file: &JvmFile<'_>,
        constants: &CodecConstants,
        hint: &str,
        type_tag: &TypeTag,
        slice: [&str; 4],
    ) -> Vec<String> {
        let [_, start, end, _]: [&str; 4] = slice;
        let mut statements: Vec<String> = Vec::default();
        let kind: ValueKind = self.value_kind(file, constants, hint, type_tag);
        if let Some(size) = self.checked_size(&kind) {
            statements.push(format!(
                "{}.checkSize({start}, {end}, {size})",
                file.rt("codec.Read")
            ));
        }
        if let Some(check) = self.validate_value(file, constants, hint, type_tag, slice) {
            statements.push(check);
        }
        statements
    }

    /// Generates the static `validate` function of the ref of a message.
    ///
    /// # Note
    /// - It accepts the bytes the `decode` function of the message accepts.
    pub(crate) fn gen_message_validate(
        &self,
        file: &JvmFile<'_>,
        locals: &Locals,
        constants: &CodecConstants,
        fields: &[StoredField],
    ) -> Function {
        let bytes: &str = locals.bytes.as_str();
        let reader: &str = locals.fields.as_str();
        let message_reader: String = file.rt("codec.MessageReader");
        let start: String = format!("{reader}.start()");
        let end: String = format!("{reader}.end()");
        let below: String = locals.below();
        let mut when: WhenStatement = WhenStatement::from(format!("{reader}.tagNumber()"));
        let mut has_cases: bool = false;
        for field in fields {
            let hint: String = self.field_hint(field.name());
            let statements: Vec<String> = self.checked_value_statements(
                file,
                constants,
                hint.as_str(),
                field.type_tag(),
                [bytes, start.as_str(), end.as_str(), below.as_str()],
            );
            if statements.is_empty() {
                continue;
            }
            let tag_number: u16 = field.field.tag_number.expect("a message field");
            let mut case: WhenCase = WhenCase::from(tag_number.to_string());
            for statement in statements {
                case.add_literal(statement);
            }
            when.add_when_case(case);
            has_cases = true;
        }
        let mut loop_: WhileLoop = WhileLoop::from(format!("{reader}.next()"));
        if has_cases {
            when.add_when_case(WhenCase::from("else").with_expression("Unit"));
            loop_.add_statement(when);
        }
        self.gen_validate_signature(file, locals)
            .with_literal(format!(
                "{}.checkLevels({})",
                file.rt("codec.Read"),
                locals.levels
            ))
            .with_statement(VarInit::from((
                Var::from((reader, message_reader.as_str())),
                format!(
                    "{message_reader}({bytes}, {}, {})",
                    locals.start, locals.end
                ),
            )))
            .with_statement(loop_)
    }

    /// Generates the static `validate` function of the ref of a variant with the `cases`.
    ///
    /// # Note
    /// - It accepts the bytes the `decode` function of the variant accepts.
    pub(crate) fn gen_variant_validate(
        &self,
        file: &JvmFile<'_>,
        locals: &Locals,
        constants: &CodecConstants,
        cases: &[(u16, Option<&TypeTag>)],
    ) -> Function {
        let bytes: &str = locals.bytes.as_str();
        let end: &str = locals.end.as_str();
        let read: String = file.rt("codec.Read");
        let int: String = file.kt("Int");
        let tag_number: &str = locals.tag_number.as_str();
        let value_start: &str = locals.value_start.as_str();
        let below: String = locals.below();
        let mut when: WhenStatement = WhenStatement::from(tag_number);
        let mut has_cases: bool = false;
        for (number, type_tag) in cases {
            let statements: Vec<String> = match type_tag {
                Some(type_tag) => self.checked_value_statements(
                    file,
                    constants,
                    "VALUE",
                    type_tag,
                    [bytes, value_start, end, below.as_str()],
                ),
                None => vec![format!("{read}.checkSize({value_start}, {end}, 0)")],
            };
            if statements.is_empty() {
                continue;
            }
            let mut case: WhenCase = WhenCase::from(number.to_string());
            for statement in statements {
                case.add_literal(statement);
            }
            when.add_when_case(case);
            has_cases = true;
        }
        let function: Function = self
            .gen_validate_signature(file, locals)
            .with_literal(format!("{read}.checkLevels({})", locals.levels));
        if !has_cases {
            return function.with_literal(format!(
                "{read}.variantTag({bytes}, {}, {end})",
                locals.start
            ));
        }
        when.add_when_case(WhenCase::from("else").with_expression("Unit"));
        function
            .with_statement(VarInit::from((
                Var::from((tag_number, int.as_str())),
                format!("{read}.variantTag({bytes}, {}, {end})", locals.start),
            )))
            .with_statement(VarInit::from((
                Var::from((value_start, int.as_str())),
                format!("{} + 2", locals.start),
            )))
            .with_statement(when)
    }
}
