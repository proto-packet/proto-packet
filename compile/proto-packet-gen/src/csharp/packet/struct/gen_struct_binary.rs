use crate::csharp::{CSharpContext, CSharpField, CSharpGenerator};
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

    /// Generates the `Write` function of the codec of a struct with the `fields` & the `layout`.
    ///
    /// # Note
    /// - The fields in whole bytes go first, then the bits, the end list & the tail.
    pub(super) fn gen_struct_write(
        &self,
        context: &CSharpContext,
        fields: &[CSharpField],
        layout: &StructLayout,
        type_path: &str,
    ) -> Function {
        let mut function: Function = self.codec_write(type_path).with_semi(Self::BELOW);
        let members = fields.iter().zip(layout.fields()).zip(layout.presences());
        let mut tail: Vec<String> = Vec::default();
        for ((field, field_layout), presence) in members {
            let write: String = self.struct_field_write(context, field, *presence);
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
                let condition: String = self.bit_condition(&fields[bit.field()], bit);
                let mask: u8 = 1 << bit.bit();
                function.add_semi(format!("{local} |= {condition} ? 0x{mask:02X} : 0"));
            }
            function.add_semi(format!("writer.WriteByte((byte){local})"));
        }
        self.add_tail_write(&mut function, tail);
        function
    }

    /// Gets the C# statement that writes the `field` with the `presence`.
    fn struct_field_write(
        &self,
        context: &CSharpContext,
        field: &CSharpField,
        presence: FieldPresence,
    ) -> String {
        let ident: &str = field.ident();
        match presence {
            FieldPresence::Required => format!(
                "{}.Write(ref writer, value.{ident}, levels)",
                context.codec_of(field.value_tag())
            ),
            FieldPresence::Bit { .. } => format!(
                "{}.WriteField(ref writer, value.{ident}, levels)",
                context.option_codec_of(field.value_tag())
            ),
            FieldPresence::Zero | FieldPresence::Empty => format!(
                "{}.Write(ref writer, value.{ident}, levels)",
                context.option_codec_of(field.value_tag())
            ),
        }
    }

    /// Gets the C# condition that sets the `bit` of the `field`.
    fn bit_condition(&self, field: &CSharpField, bit: StructBit) -> String {
        if bit.is_presence() {
            field.presence("value")
        } else if field.is_optional() {
            format!("value.{} == true", field.ident())
        } else {
            format!("value.{}", field.ident())
        }
    }

    /// Adds the statements that write the end list & the `tail` of a struct to the `function`.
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

    /// Generates the `Read` function of the codec of a struct with the `fields` & the `layout`.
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
    /// - A struct with a tail checks its end list, & has the bytes from it as `tail`.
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

    /// Gets the C# value of the `field` with the `field_layout` & the `presence`.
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
