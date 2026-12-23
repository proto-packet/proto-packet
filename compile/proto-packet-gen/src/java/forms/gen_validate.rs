use crate::java::{JavaCase, JavaGenerator, LaidField, Locals, Primitive, StoredField, ValueKind};
use crate::jvm::{CodecConstants, Form, JvmFile, JvmTypes};
use crate::{FieldLayout, FieldPresence, StructLayout};
use code_gen::java::{
    Access, Function, IfStatement, Modifier, Signature, SwitchCase, SwitchStatement, Var,
    WhileLoop, WithAccess, WithComments, WithModifiers, WithVarParams,
};
use code_gen::{Block, WithStatements};
use proto_packet_tree::TypeTag;

impl JavaGenerator {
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
                    Primitive::TimeOfDay => "timeOfDay",
                    _ => return None,
                };
                Some(format!("{read}.{read_function}({bytes}, {start})"))
            }
            ValueKind::String => Some(format!("{read}.checkString({bytes}, {start}, {end})")),
            ValueKind::Uuid | ValueKind::Int128 => None,
            ValueKind::Enum(_) | ValueKind::Packet(_) => unreachable!("a named type is checked"),
            ValueKind::Codec(codec) => Some(format!(
                "{codec}.validate({bytes}, {start}, {end}, {levels})"
            )),
        }
    }

    /// Creates the static `validate` function of a ref.
    fn gen_validate_signature(&self, file: &JvmFile<'_>, locals: &Locals) -> Function {
        let mut function: Function = Function::from(
            Signature::from("validate")
                .with_param(Var::from((locals.bytes.as_str(), "byte[]")))
                .with_param(Var::from((locals.start.as_str(), "int")))
                .with_param(Var::from((locals.end.as_str(), "int")))
                .with_param(Var::from((locals.levels.as_str(), "int")))
                .with_throws(file.rt("DecodeException")),
        )
        .with_access(Access::Public)
        .with_modifier(Modifier::Static);
        function.add_comment(" Checks the bytes are an encoding of a value, without decoding it.");
        function.add_comment("");
        function.add_comment(format!(" @param {} the bytes", locals.bytes));
        function.add_comment(format!(" @param {} the start of the value", locals.start));
        function.add_comment(format!(" @param {} the end of the value", locals.end));
        function.add_comment(format!(
            " @param {} the levels left for the value",
            locals.levels
        ));
        function
            .add_comment(" @throws DecodeException if the bytes are not an encoding of a value");
        function
    }

    /// Gets the hint of the name of a codec constant of the `field`. (ex: `POINTS`)
    pub(crate) fn field_hint(&self, field: &StoredField) -> String {
        crate::upper_snake_case(field.field.camel())
    }
}

impl JavaGenerator {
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
            .with_semi(format!("{read}.checkLevels({})", locals.levels))
            .with_semi(format!(
                "{read}.{check_size}({start}, {end}, {})",
                layout.size()
            ));
        let bit = |offset: usize, bit: u8| -> String {
            format!("{read}.bit({bytes}, {}, {bit})", self.offset(start, offset))
        };
        for field in fields {
            let hint: String = self.field_hint(&field.stored);
            let type_tag: &TypeTag = field.stored.field.type_tag;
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
                                function.add_semi(check);
                            }
                        }
                        FieldPresence::Zero => {}
                        FieldPresence::Bit { offset: o, bit: b } => {
                            let absent: String =
                                format!("{read}.checkAbsent({bytes}, {at}, {size})");
                            let statement: IfStatement = match check {
                                Some(check) => IfStatement::from(bit(o, b))
                                    .with_success_statements(Block::default().with_semi(check))
                                    .with_else_statements(Block::default().with_semi(absent)),
                                None => IfStatement::from(format!("!{}", bit(o, b)))
                                    .with_success_statements(Block::default().with_semi(absent)),
                            };
                            function.add_statement(statement);
                        }
                        FieldPresence::Empty => unreachable!("a variant is never fixed-size"),
                    }
                }
                (FieldLayout::Bit { offset, bit: b }, FieldPresence::Bit { offset: o, bit: p }) => {
                    function.add_statement(
                        IfStatement::from(format!("!{}", bit(o, p))).with_success_statements(
                            Block::default().with_semi(format!(
                                "{read}.checkAbsentBit({bytes}, {}, {b})",
                                self.offset(start, offset)
                            )),
                        ),
                    );
                }
                (FieldLayout::Bit { .. } | FieldLayout::Tail { .. }, _) => {}
            }
        }
        if let Some((offset, used)) = layout.partial_bits_byte() {
            function.add_semi(format!(
                "{read}.checkBitPadding({bytes}, {}, {used})",
                self.offset(start, offset)
            ));
        }
        self.add_struct_tail_validate(file, locals, constants, layout, fields, &mut function);
        function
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
        let ends: String = file.local("ends");
        let entry_start: String = file.local("entryStart");
        let entry_end: String = file.local("entryEnd");
        let tail: Vec<&LaidField> = fields
            .iter()
            .filter(|field: &&LaidField| matches!(field.layout, FieldLayout::Tail { .. }))
            .collect();
        if tail.is_empty() {
            return;
        }
        let count: usize = layout.ends_count();
        if count > 0 {
            function.add_semi(format!(
                "int {ends} = {}",
                self.offset(start, layout.ends_offset())
            ));
            function.add_semi(format!("int {entry_start} = {ends} + {}", 4 * count));
        } else {
            function.add_semi(format!(
                "int {entry_start} = {}",
                self.offset(start, layout.ends_offset())
            ));
        }
        for (index, field) in tail.into_iter().enumerate() {
            let entry_end_value: String = if index < count {
                format!("{read}.end({bytes}, {ends}, {index}, {entry_start}, {end})")
            } else {
                end.to_string()
            };
            if index == 0 {
                function.add_semi(format!("int {entry_end} = {entry_end_value}"));
            } else {
                function.add_semi(format!("{entry_start} = {entry_end}"));
                function.add_semi(format!("{entry_end} = {entry_end_value}"));
            }
            let hint: String = self.field_hint(&field.stored);
            let check: Option<String> = self.validate_value(
                file,
                constants,
                hint.as_str(),
                field.stored.field.type_tag,
                [
                    bytes,
                    entry_start.as_str(),
                    entry_end.as_str(),
                    below.as_str(),
                ],
            );
            let absent: String = format!("{read}.checkAbsentEntry({entry_start}, {entry_end})");
            match (field.presence, check) {
                (FieldPresence::Required, Some(check)) => function.add_semi(check),
                (FieldPresence::Required, None) => {}
                (FieldPresence::Bit { offset, bit }, check) => {
                    let present: String =
                        format!("{read}.bit({bytes}, {}, {bit})", self.offset(start, offset));
                    let statement: IfStatement = match check {
                        Some(check) => IfStatement::from(present)
                            .with_success_statements(Block::default().with_semi(check))
                            .with_else_statements(Block::default().with_semi(absent)),
                        None => IfStatement::from(format!("!{present}"))
                            .with_success_statements(Block::default().with_semi(absent)),
                    };
                    function.add_statement(statement);
                }
                (FieldPresence::Empty, Some(check)) => function.add_statement(
                    IfStatement::from(format!("{entry_start} != {entry_end}"))
                        .with_success_statements(Block::default().with_semi(check)),
                ),
                (FieldPresence::Empty, None) => {}
                (FieldPresence::Zero, _) => unreachable!("an enum is never in the tail"),
            }
        }
    }
}

impl JavaGenerator {
    //! Messages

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
    ) -> Block {
        let [_, start, end, _]: [&str; 4] = slice;
        let mut block: Block = Block::default();
        let kind: ValueKind = self.value_kind(file, constants, hint, type_tag);
        if let Some(size) = self.checked_size(&kind) {
            block.add_semi(format!(
                "{}.checkSize({start}, {end}, {size})",
                file.rt("codec.Read")
            ));
        }
        if let Some(check) = self.validate_value(file, constants, hint, type_tag, slice) {
            block.add_semi(check);
        }
        block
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
        let reader: String = file.local("fields");
        let message_reader: String = file.rt("codec.MessageReader");
        let start: String = format!("{reader}.start()");
        let end: String = format!("{reader}.end()");
        let below: String = locals.below();
        let mut loop_: WhileLoop = WhileLoop::from(format!("{reader}.next()"));
        let mut switch: SwitchStatement = SwitchStatement::from(format!("{reader}.tagNumber()"));
        let mut has_cases: bool = false;
        for field in fields {
            let hint: String = self.field_hint(field);
            let block: Block = self.checked_value_statements(
                file,
                constants,
                hint.as_str(),
                field.field.type_tag,
                [bytes, start.as_str(), end.as_str(), below.as_str()],
            );
            if block.statements().is_empty() {
                continue;
            }
            let mut case: SwitchCase =
                SwitchCase::from(field.field.tag_number.expect("a message field").to_string());
            for statement in Vec::from(block) {
                case.add_boxed_statement(statement);
            }
            switch.add_switch_case(case);
            has_cases = true;
        }
        if has_cases {
            switch.add_switch_case(SwitchCase::default());
            loop_.add_statement(switch);
        }
        self.gen_validate_signature(file, locals)
            .with_semi(format!(
                "{}.checkLevels({})",
                file.rt("codec.Read"),
                locals.levels
            ))
            .with_semi(format!(
                "{message_reader} {reader} = new {message_reader}({bytes}, {}, {})",
                locals.start, locals.end
            ))
            .with_statement(loop_)
    }
}

impl JavaGenerator {
    //! Variants

    /// Generates the static `validate` function of the ref of a variant.
    ///
    /// # Note
    /// - It accepts the bytes the `decode` function of the variant accepts.
    pub(crate) fn gen_variant_validate(
        &self,
        file: &JvmFile<'_>,
        locals: &Locals,
        constants: &CodecConstants,
        cases: &[JavaCase],
    ) -> Function {
        let bytes: &str = locals.bytes.as_str();
        let end: &str = locals.end.as_str();
        let read: String = file.rt("codec.Read");
        let tag_number: String = file.local("tagNumber");
        let value_start: String = file.local("valueStart");
        let below: String = locals.below();
        let mut switch: SwitchStatement = SwitchStatement::from(tag_number.as_str());
        for case in cases {
            let block: Block = match case.case.type_tag() {
                Some(type_tag) => self.checked_value_statements(
                    file,
                    constants,
                    "VALUE",
                    type_tag,
                    [bytes, value_start.as_str(), end, below.as_str()],
                ),
                None => {
                    Block::default().with_semi(format!("{read}.checkSize({value_start}, {end}, 0)"))
                }
            };
            if block.statements().is_empty() {
                continue;
            }
            let mut switch_case: SwitchCase = SwitchCase::from(case.tag_number().to_string());
            for statement in Vec::from(block) {
                switch_case.add_boxed_statement(statement);
            }
            switch.add_switch_case(switch_case);
        }
        let mut function: Function = self
            .gen_validate_signature(file, locals)
            .with_semi(format!("{read}.checkLevels({})", locals.levels));
        if switch.switch_cases().is_empty() {
            function.add_semi(format!(
                "{read}.variantTag({bytes}, {}, {end})",
                locals.start
            ));
            return function;
        }
        switch.add_switch_case(SwitchCase::default());
        function
            .with_semi(format!(
                "int {tag_number} = {read}.variantTag({bytes}, {}, {end})",
                locals.start
            ))
            .with_semi(format!("int {value_start} = {} + 2", locals.start))
            .with_statement(switch)
    }
}
