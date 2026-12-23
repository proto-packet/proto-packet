use crate::csharp::{CSharpContext, CSharpField, CSharpGenerator, ValueForm};
use crate::{FieldLayout, FieldPresence, StructBit, StructLayout};
use code_gen::WithStatements;
use code_gen::csharp::Function;

impl CSharpGenerator {
    //! Constants

    /// The namespace of the codecs of the runtime, with a trailing `.`.
    const CODECS_DOT: &str = "global::ProtoPacket.Codecs.";
}

impl CSharpGenerator {
    //! Struct Write

    /// Generates the `Write` function of the codec of a struct with the `fields` and the `layout`.
    pub(super) fn gen_struct_write(
        &self,
        context: &CSharpContext,
        fields: &[CSharpField],
        layout: &StructLayout,
        type_path: &str,
    ) -> Function {
        let mut function: Function = self.codec_write(type_path);
        self.add_struct_write(&mut function, context, fields, layout, ValueForm::Native);
        function
    }

    /// Adds the statements that write a struct of the `form` with the `fields` and the `layout` to
    /// the `function`.
    ///
    /// # Note
    /// - The fields in whole bytes go first, then the bits, the end list and the tail.
    pub(super) fn add_struct_write(
        &self,
        function: &mut Function,
        context: &CSharpContext,
        fields: &[CSharpField],
        layout: &StructLayout,
        form: ValueForm,
    ) {
        function.add_semi(Self::BELOW);
        let members = fields.iter().zip(layout.fields()).zip(layout.presences());
        let mut tail: Vec<String> = Vec::default();
        for ((field, field_layout), presence) in members {
            let write: String = self.struct_field_write(context, field, *presence, form);
            match field_layout {
                FieldLayout::Bytes { .. } => function.add_semi(write),
                FieldLayout::Bit { .. } => {}
                FieldLayout::Tail { .. } => tail.push(write),
            }
        }
        for (index, bits) in layout.bits().into_iter().enumerate() {
            let local: String = format!("bits{index}");
            function.add_semi(format!("int {local} = 0"));
            for bit in bits {
                let condition: String = self.bit_condition(&fields[bit.field()], bit, form);
                let mask: u8 = 1 << bit.bit();
                function.add_semi(format!("{local} |= {condition} ? 0x{mask:02X} : 0"));
            }
            function.add_semi(format!("writer.WriteByte((byte){local})"));
        }
        self.add_tail_write(function, tail);
    }

    /// Gets the C# statement that writes the `field` of the `form` with the `presence`.
    fn struct_field_write(
        &self,
        context: &CSharpContext,
        field: &CSharpField,
        presence: FieldPresence,
        form: ValueForm,
    ) -> String {
        let value: String = format!("value.{}", field.form_property(form));
        match presence {
            FieldPresence::Required => self.write_call(
                form,
                field.value_encoder(context, form).as_str(),
                field.value_type(context, form).as_str(),
                value.as_str(),
            ),
            FieldPresence::Bit { .. } => format!(
                "{}.WriteField(ref writer, {value}, levels)",
                field.option_encoder(context, form)
            ),
            FieldPresence::Zero | FieldPresence::Empty => self.write_call(
                form,
                field.option_encoder(context, form).as_str(),
                field.option_type(context, form).as_str(),
                value.as_str(),
            ),
        }
    }

    /// Gets the C# condition that sets the `bit` of the `field` of the `form`.
    fn bit_condition(&self, field: &CSharpField, bit: StructBit, form: ValueForm) -> String {
        let ident: &str = field.form_property(form);
        if bit.is_presence() {
            field.form_presence(form, "value")
        } else if field.is_optional() {
            format!("value.{ident} == true")
        } else {
            format!("value.{ident}")
        }
    }

    /// Adds the statements that write the end list and the `tail` of a struct to the `function`.
    ///
    /// # Note
    /// - The `tail` has the statement that writes each entry.
    fn add_tail_write(&self, function: &mut Function, tail: Vec<String>) {
        let count: usize = tail.len();
        if count > 1 {
            function.add_semi("int ends = writer.Position");
            function.add_semi(format!(
                "writer.WriteZeros({})",
                StructLayout::END_SIZE * (count - 1)
            ));
        }
        for (index, write) in tail.into_iter().enumerate() {
            function.add_semi(write);
            if index + 1 < count {
                function.add_semi(format!("writer.SetEnd(ends, {index})"));
            }
        }
    }
}

impl CSharpGenerator {
    //! Struct Read

    /// Generates the `Read` function of the codec of a struct with the `fields` and the `layout`.
    pub(super) fn gen_struct_read(
        &self,
        context: &CSharpContext,
        fields: &[CSharpField],
        layout: &StructLayout,
        type_path: &str,
    ) -> Function {
        let mut function: Function = self.codec_read(type_path).with_semi(Self::BELOW);
        self.add_struct_size_check(&mut function, layout);
        self.add_struct_bits_read(&mut function, layout);
        let values: Vec<String> = fields
            .iter()
            .zip(layout.fields())
            .zip(layout.presences())
            .map(|((field, field_layout), presence)| {
                self.struct_field_read(context, field, layout, *field_layout, *presence)
            })
            .collect();
        self.add_new_value(&mut function, type_path, fields, values, None);
        function
    }

    /// Adds the statements that check the size of a struct with the `layout` to the `function`.
    ///
    /// # Note
    /// - A struct with a tail checks its end list, and has the bytes from it as `tail`.
    fn add_struct_size_check(&self, function: &mut Function, layout: &StructLayout) {
        let codecs: &str = Self::CODECS_DOT;
        if layout.is_fixed_size() {
            function.add_semi(format!("{codecs}Check.Exact(source, {})", layout.size()));
        } else {
            let offset: usize = layout.ends_offset();
            let count: usize = layout.ends_count() + 1;
            function.add_semi(format!("{codecs}Check.AtLeast(source, {offset})"));
            function.add_semi(format!("{} tail = source[{offset}..]", Self::BYTES));
            function.add_semi(format!("{codecs}Ends.Validate(tail, {count})"));
        }
    }

    /// Adds the statements that read the bytes of the bits of a struct to the `function`.
    ///
    /// # Note
    /// - The unused bits of the last byte must be 0.
    fn add_struct_bits_read(&self, function: &mut Function, layout: &StructLayout) {
        for index in 0..layout.bits_size() {
            let offset: usize = layout.bits_offset() + index;
            function.add_semi(format!("byte bits{index} = source[{offset}]"));
        }
        if let Some((offset, used)) = layout.partial_bits_byte() {
            function.add_semi(format!(
                "{}Check.UnusedBits(bits{}, {used})",
                Self::CODECS_DOT,
                offset - layout.bits_offset()
            ));
        }
    }

    /// Gets the C# value of the `field` with the `field_layout` and the `presence`.
    fn struct_field_read(
        &self,
        context: &CSharpContext,
        field: &CSharpField,
        layout: &StructLayout,
        field_layout: FieldLayout,
        presence: FieldPresence,
    ) -> String {
        let value_tag = field.value_tag();
        let source: String = match field_layout {
            FieldLayout::Bytes { offset, size } => format!("source.Slice({offset}, {size})"),
            FieldLayout::Bit { offset, bit } => {
                let value: String = self.bit_read(layout, offset, bit);
                return match presence {
                    FieldPresence::Bit { offset, bit } => format!(
                        "{}Optionals.ReadBit({}, {value})",
                        Self::CODECS_DOT,
                        self.bit_read(layout, offset, bit)
                    ),
                    _ => value,
                };
            }
            FieldLayout::Tail { count, index, .. } => {
                format!(
                    "{}Ends.Value(tail, {}, {index})",
                    Self::CODECS_DOT,
                    count + 1
                )
            }
        };
        match presence {
            FieldPresence::Required => {
                format!("{}.Read({source}, levels)", context.codec_of(value_tag))
            }
            FieldPresence::Bit { offset, bit } => format!(
                "{}.ReadField({source}, {}, levels)",
                context.option_codec_of(value_tag),
                self.bit_read(layout, offset, bit)
            ),
            FieldPresence::Zero | FieldPresence::Empty => {
                format!(
                    "{}.Read({source}, levels)",
                    context.option_codec_of(value_tag)
                )
            }
        }
    }

    /// Gets the C# condition that the bit of a struct with the `layout` is 1.
    ///
    /// # Note
    /// - The bit is the `bit` of the byte at the `offset`.
    fn bit_read(&self, layout: &StructLayout, offset: usize, bit: u8) -> String {
        let mask: u8 = 1 << bit;
        format!(
            "(bits{} & 0x{mask:02X}) != 0",
            offset - layout.bits_offset()
        )
    }
}

impl CSharpGenerator {
    //! Struct Validate

    /// Generates the `Validate` function of the codec of a struct with the `fields` and the
    /// `layout`.
    ///
    /// # Note
    /// - The bytes are checked like they are read, without reading the values.
    pub(super) fn gen_struct_validate(
        &self,
        context: &CSharpContext,
        fields: &[CSharpField],
        layout: &StructLayout,
    ) -> Function {
        let mut function: Function = self.codec_validate().with_semi(Self::BELOW);
        self.add_struct_size_check(&mut function, layout);
        if let Some((offset, used)) = layout.partial_bits_byte() {
            function.add_semi(format!(
                "{}Check.UnusedBits(source[{offset}], {used})",
                Self::CODECS_DOT
            ));
        }
        let members = fields.iter().zip(layout.fields()).zip(layout.presences());
        for ((field, field_layout), presence) in members {
            if let Some(statement) =
                self.struct_field_validate(context, field, *field_layout, *presence)
            {
                function.add_semi(statement);
            }
        }
        function
    }

    /// Gets the C# statement that validates the `field` with the `field_layout` and the `presence`.
    ///
    /// # Note
    /// - A required bit is always valid.
    fn struct_field_validate(
        &self,
        context: &CSharpContext,
        field: &CSharpField,
        field_layout: FieldLayout,
        presence: FieldPresence,
    ) -> Option<String> {
        let value_tag = field.value_tag();
        let source: String = match field_layout {
            FieldLayout::Bytes { offset, size } => format!("source.Slice({offset}, {size})"),
            FieldLayout::Bit { offset, bit } => {
                return match presence {
                    FieldPresence::Bit {
                        offset: presence_offset,
                        bit: presence_bit,
                    } => Some(format!(
                        "_ = {}Optionals.ReadBit({}, {})",
                        Self::CODECS_DOT,
                        self.byte_bit("source", presence_offset, presence_bit),
                        self.byte_bit("source", offset, bit)
                    )),
                    _ => None,
                };
            }
            FieldLayout::Tail { count, index, .. } => {
                format!(
                    "{}Ends.Value(tail, {}, {index})",
                    Self::CODECS_DOT,
                    count + 1
                )
            }
        };
        Some(match presence {
            FieldPresence::Required => format!(
                "{}.Validate({source}, levels)",
                context.ref_codec_of(value_tag)
            ),
            FieldPresence::Bit { offset, bit } => format!(
                "{}Optionals.ValidateField<{}, {}, {}>({source}, {}, levels)",
                Self::CODECS_DOT,
                context.type_of(value_tag),
                context.ref_type_of(value_tag),
                context.ref_codec_of(value_tag),
                self.byte_bit("source", offset, bit)
            ),
            FieldPresence::Zero | FieldPresence::Empty => format!(
                "{}.Validate({source}, levels)",
                context.ref_option_codec_of(value_tag)
            ),
        })
    }

    /// Gets the C# condition that the `bit` of the byte at the `offset` of the C# `bytes` is 1.
    pub(crate) fn byte_bit(&self, bytes: &str, offset: usize, bit: u8) -> String {
        let mask: u8 = 1 << bit;
        format!("({bytes}[{offset}] & 0x{mask:02X}) != 0")
    }
}

impl CSharpGenerator {
    //! Struct Ref

    /// Gets the C# ref of the `field` with the `field_layout` and the `presence`, from the bytes of
    /// a ref.
    pub(super) fn struct_field_ref(
        &self,
        context: &CSharpContext,
        field: &CSharpField,
        field_layout: FieldLayout,
        presence: FieldPresence,
    ) -> String {
        let value_tag = field.value_tag();
        let bytes: &str = "_bytes.Span";
        let source: String = match field_layout {
            FieldLayout::Bytes { offset, size } => format!("_bytes.Slice({offset}, {size})"),
            FieldLayout::Bit { offset, bit } => {
                let value: String = self.byte_bit(bytes, offset, bit);
                return match presence {
                    FieldPresence::Bit {
                        offset: presence_offset,
                        bit: presence_bit,
                    } => format!(
                        "{} ? {value} : null",
                        self.byte_bit(bytes, presence_offset, presence_bit)
                    ),
                    _ => value,
                };
            }
            FieldLayout::Tail { ends, count, index } => format!(
                "{}Ends.Slice(_bytes[{ends}..], {}, {index})",
                Self::CODECS_DOT,
                count + 1
            ),
        };
        match presence {
            FieldPresence::Required => {
                format!("{}.ReadRef({source})", context.ref_codec_of(value_tag))
            }
            FieldPresence::Bit { offset, bit } => {
                let read: String = format!("{}.ReadRef({source})", context.ref_codec_of(value_tag));
                self.present_ref(context, field, self.byte_bit(bytes, offset, bit), read)
            }
            FieldPresence::Zero | FieldPresence::Empty => format!(
                "{}.ReadRef({source})",
                context.ref_option_codec_of(value_tag)
            ),
        }
    }
}
