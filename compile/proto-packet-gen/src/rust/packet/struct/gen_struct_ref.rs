use crate::rust::{
    FieldKind, Form, RustGenerator, StructContext, StructFieldContext, TypeDecContext, TypedField,
};
use crate::{FieldLayout, FieldPresence};
use code_gen::rust::{
    Function, ImplBlock, Receiver, Signature, WithComments, WithFunctions, WithGenerics,
    WithReceiver, WithResult,
};
use code_gen::{Block, WithStatements};
use proto_packet_tree::{GeneralType, TimeType, TypeTag};

impl RustGenerator {
    //! Struct Refs

    /// Generates the code of the ref form of the struct into the `block`.
    pub(crate) fn gen_struct_ref(&self, context: &StructContext, block: &mut Block) {
        block.add_statement(self.gen_ref_dec(context));
        block.add_empty_line();
        block.add_statement(self.gen_ref_validation(context));
        block.add_empty_line();
        block.add_statement(self.gen_ref_construction(context));
        block.add_empty_line();
        block.add_statement(self.gen_ref_eq_native(context));
        block.add_empty_line();
        block.add_statement(self.gen_ref_eq_buf(context));
        block.add_empty_line();
        block.add_statement(self.gen_ref_conversions(context));
        if !context.fields().is_empty() {
            block.add_empty_line();
            block.add_statement(self.gen_ref_fields(context));
        }
        block.add_empty_line();
        block.add_statement(self.gen_encoded_form_encoding(context, self.ref_type(context, "'_")));
        block.add_empty_line();
        block.add_statement(self.gen_struct_ref_decoding(context));
    }

    /// Generates the impl block with the validation, for the other encoded forms too.
    ///
    /// # Note
    /// - A fixed-size struct is exactly its size.
    /// - A variable-size struct is at least its header, with a valid end list.
    /// - The unused bits are in the last byte of the bits, right before the end list.
    fn gen_ref_validation(&self, context: &StructContext) -> ImplBlock {
        let io: &str = Self::SUPPORT_LOCAL;
        let size: usize = context.layout().size();
        let used_bits: usize = context.layout().bit_count() % 8;
        let check_len: String = if context.layout().is_fixed_size() {
            format!("{io}::check_exact_len(bytes, {size})?")
        } else {
            format!(
                "{io}::check_tail(bytes, {}, {})?",
                context.layout().ends_offset(),
                context.layout().ends_count()
            )
        };
        let mut validate: Function = self.gen_ref_validate(context, true);
        validate.add_semi(check_len);
        if used_bits != 0 {
            validate.add_semi(format!(
                "{io}::check_unused_bits(bytes[{}], {used_bits})?",
                context.layout().ends_offset() - 1
            ));
        }
        for field in context.fields() {
            if let Some(check) = self.field_check(context, field) {
                validate.add_literal(check);
            }
        }
        validate.add_literal("Ok(())");
        self.gen_ref_validation_block(context, validate)
    }

    /// Gets the statement that checks the `field`.
    ///
    /// # Note
    /// - The length of the `bytes` & the end list are checked first.
    /// - A field with a presence bit is checked when the bit is 1.
    /// - A field whose presence bit is 0 is checked to be zeros or an empty entry.
    fn field_check(&self, context: &StructContext, field: &StructFieldContext) -> Option<String> {
        let io: &str = Self::SUPPORT_LOCAL;
        let type_check: Option<String> = self.type_check(context, field);
        let FieldPresence::Bit { offset, bit } = field.presence() else {
            return type_check.map(|check: String| format!("{check};"));
        };
        let present: String =
            format!("unsafe {{ {io}::decode_bool_bit_unchecked(bytes, {offset}, {bit}) }}");
        let absent_check: String = match field.layout() {
            FieldLayout::Bytes { offset, size } => {
                format!("{io}::check_absent(bytes, {offset}, {size})?")
            }
            FieldLayout::Bit { offset, bit } => {
                format!("{io}::check_absent_bit(bytes, {offset}, {bit})?")
            }
            FieldLayout::Tail { ends, count, index } => {
                format!(
                    "{io}::check_absent_entry(unsafe {{ {} }})?",
                    self.tail_entry_expression("bytes", io, ends, count, index)
                )
            }
        };
        Some(match type_check {
            Some(check) => format!("if {present} {{ {check}; }} else {{ {absent_check}; }}"),
            None => format!("if !{present} {{ {absent_check}; }}"),
        })
    }

    /// Gets the expression that checks the value of the `field`.
    ///
    /// # Note
    /// - A struct, a list, an array or a map is checked by the validation of its own ref.
    /// - An enum is never 0. An enum that is absent when it is 0 has no check.
    fn type_check(&self, context: &StructContext, field: &StructFieldContext) -> Option<String> {
        let io: &str = Self::SUPPORT_LOCAL;
        if *field.kind() == FieldKind::Enum {
            return match (field.presence(), field.layout()) {
                (FieldPresence::Zero, _) => None,
                (_, FieldLayout::Bytes { offset, .. }) => {
                    Some(format!("{io}::check_enum(bytes, {offset})?"))
                }
                (_, FieldLayout::Bit { .. } | FieldLayout::Tail { .. }) => None,
            };
        }
        let is_nested: bool = self.is_nested_field(context, field);
        if let Some(validate) = self.validate_path(field, is_nested) {
            return self.ref_check(field, validate.as_str(), is_nested);
        }
        match (field.type_tag(), field.layout()) {
            (TypeTag::Float(float), FieldLayout::Bytes { offset, .. }) => {
                Some(format!("{io}::check_{}(bytes, {offset})?", float.name()))
            }
            (TypeTag::General(GeneralType::Character), FieldLayout::Bytes { offset, .. }) => {
                Some(format!("{io}::check_char(bytes, {offset})?"))
            }
            (TypeTag::Time(TimeType::TimeOfDay), FieldLayout::Bytes { offset, .. }) => {
                Some(format!("{io}::check_time_of_day(bytes, {offset})?"))
            }
            (TypeTag::General(GeneralType::String), FieldLayout::Tail { ends, count, index }) => {
                Some(format!(
                    "{io}::check_utf8(unsafe {{ {} }})?",
                    self.tail_entry_expression("bytes", io, ends, count, index)
                ))
            }
            _ => None,
        }
    }

    /// Gets the path of the function that validates the bytes of the `field`.
    ///
    /// # Note
    /// - The function takes the levels left for the values of the field if `is_nested`.
    /// - A value & a string have no ref, so they have no such function.
    /// - The ref of a type that doesn't count its levels has no function that takes levels.
    /// - The `Element` impl checks the levels of a type that doesn't count its levels.
    /// - The `support` module is imported in the validation.
    fn validate_path(&self, field: &StructFieldContext, is_nested: bool) -> Option<String> {
        let io: &str = Self::SUPPORT_LOCAL;
        let validate: &str = if is_nested {
            "validate_nested"
        } else {
            "validate"
        };
        match field.kind() {
            FieldKind::TypeDec { path, .. } if is_nested && !field.levels().is_counted() => Some(
                format!("<{path} as {io}::Element>::validate_nested_element"),
            ),
            FieldKind::TypeDec { ref_path, .. } => Some(format!("{ref_path}::{validate}")),
            FieldKind::List { base } => Some(format!("{io}::ListRef::<{base}>::{validate}")),
            FieldKind::Array { base, len, .. } => {
                Some(format!("{io}::ArrayRef::<{base}, {len}>::{validate}"))
            }
            FieldKind::Set { base, .. } => Some(format!("{io}::SetRef::<{base}>::{validate}")),
            FieldKind::Map { key, value, .. } => {
                Some(format!("{io}::MapRef::<{key}, {value}>::{validate}"))
            }
            FieldKind::Element { element } => {
                Some(format!("<{element} as {io}::Element>::{validate}_element"))
            }
            FieldKind::Value | FieldKind::String | FieldKind::Enum => None,
        }
    }

    /// Gets the expression that checks the bytes of the `field` with the `validate` function.
    ///
    /// # Note
    /// - The function takes the levels left for the values of the field if `is_nested`.
    /// - A field that is absent when its entry is empty is only checked when its entry isn't.
    /// - The values of the field are a level below the struct.
    fn ref_check(
        &self,
        field: &StructFieldContext,
        validate: &str,
        is_nested: bool,
    ) -> Option<String> {
        let levels: &str = if is_nested { ", levels - 1" } else { "" };
        match field.layout() {
            FieldLayout::Tail { ends, count, index }
                if field.presence() == FieldPresence::Empty =>
            {
                let entry: String = format!(
                    "unsafe {{ {}::read_optional_tail_unchecked(bytes, {ends}, {count}, {index}) }}",
                    Self::SUPPORT_LOCAL
                );
                Some(if is_nested {
                    format!("{entry}.map_or(Ok(()), |entry: &[u8]| {validate}(entry{levels}))?")
                } else {
                    format!("{entry}.map_or(Ok(()), {validate})?")
                })
            }
            FieldLayout::Bytes { offset, size } => Some(format!(
                "{validate}(&bytes[{offset}..{}]{levels})?",
                offset + size
            )),
            FieldLayout::Tail { ends, count, index } => Some(format!(
                "{validate}(unsafe {{ {} }}{levels})?",
                self.tail_entry_expression("bytes", Self::SUPPORT_LOCAL, ends, count, index)
            )),
            FieldLayout::Bit { .. } => None,
        }
    }

    /// Generates the impl block with the getters of the fields.
    fn gen_ref_fields(&self, context: &StructContext) -> ImplBlock {
        let mut fields: ImplBlock = ImplBlock::from(self.ref_type(context, "'a"))
            .with_generic("'a")
            .with_comment(" Fields");
        for field in context.fields() {
            let signature: Signature = Signature::from(self.getter_ident(field))
                .with_receiver(Receiver::Borrowed)
                .with_result(self.field_getter_type(field, Form::Ref, "'a"));
            fields.add_function(
                self.gen_field_getter(field, Form::Ref, signature)
                    .with_literal(self.getter_expression(field)),
            );
        }
        fields
    }

    /// Gets the expression that reads the `field`, as `None` when its presence bit is 0.
    ///
    /// # Note
    /// - A field that is absent when it is zeros or when its entry is empty is read as an `Option`.
    fn getter_expression(&self, field: &StructFieldContext) -> String {
        let read: String = self.read_expression(field, "self.bytes");
        match field.presence() {
            FieldPresence::Bit { offset, bit } => format!(
                "if unsafe {{ {}::decode_bool_bit_unchecked(self.bytes, {offset}, {bit}) }} {{ Some({read}) }} else {{ None }}",
                Self::SUPPORT
            ),
            FieldPresence::Required | FieldPresence::Zero | FieldPresence::Empty => read,
        }
    }

    /// Generates the impl block with the decoding, through the `decode_unchecked` of the native type.
    fn gen_struct_ref_decoding(&self, context: &StructContext) -> ImplBlock {
        let native: String = self.form_ident(context, Form::Native);
        self.gen_ref_decoding(
            context,
            format!("unsafe {{ super::{native}::decode_unchecked(self.bytes) }}"),
        )
    }
}
