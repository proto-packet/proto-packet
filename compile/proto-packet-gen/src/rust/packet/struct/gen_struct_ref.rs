use crate::rust::{
    FieldKind, Form, RustGenerator, StructContext, StructFieldContext, TypeDecContext, TypedField,
    ValueCheck,
};
use crate::{FieldLayout, FieldPresence};
use code_gen::rust::{
    Function, ImplBlock, Receiver, Signature, WithComments, WithFunctions, WithGenerics,
    WithReceiver, WithResult,
};
use code_gen::{Block, WithStatements};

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
        if self.has_writers() {
            block.add_empty_line();
            block.add_statement(self.gen_ref_eq_buf(context));
        }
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
        block.add_empty_line();
        block.add_statement(self.gen_encoded_form_source(context, self.ref_type(context, "'_")));
    }

    /// Generates the impl block with the validation, for the other encoded forms too.
    fn gen_ref_validation(&self, context: &StructContext) -> ImplBlock {
        let mut validate: Function = self.gen_ref_validate(context, true);
        validate.add_semi(self.len_check(context));
        if let Some(check) = self.unused_bits_check(context) {
            validate.add_semi(check);
        }
        for field in context.fields() {
            if let Some(check) = self.field_check(context, field) {
                validate.add_literal(check);
            }
        }
        validate.add_literal("Ok(())");
        self.gen_ref_validation_block(context, validate)
    }

    /// Gets the expression that checks the length of the `bytes`.
    ///
    /// # Note
    /// - A fixed-size struct is exactly its size.
    /// - A variable-size struct is at least its header, with a valid end list.
    fn len_check(&self, context: &StructContext) -> String {
        let support: &str = Self::SUPPORT_LOCAL;
        if context.layout().is_fixed_size() {
            format!(
                "{support}::check_exact_len(bytes, {})?",
                context.layout().size()
            )
        } else {
            format!(
                "{support}::check_tail(bytes, {}, {})?",
                context.layout().ends_offset(),
                context.layout().ends_count()
            )
        }
    }

    /// Gets the expression that checks the unused bits, if the last byte of the bits has any.
    ///
    /// # Note
    /// - The last byte of the bits is right before the end list.
    fn unused_bits_check(&self, context: &StructContext) -> Option<String> {
        let (offset, used): (usize, usize) = context.layout().partial_bits_byte()?;
        Some(format!(
            "{}::check_unused_bits(bytes[{offset}], {used})?",
            Self::SUPPORT_LOCAL
        ))
    }

    /// Gets the statement that checks the `field`.
    ///
    /// # Note
    /// - The length of the `bytes` and the end list are checked first.
    /// - A check that reads a presence bit or the tail is unsafe, so it is one unsafe block.
    fn field_check(&self, context: &StructContext, field: &StructFieldContext) -> Option<String> {
        let type_check: Option<String> = self.type_check(context, field);
        let check: String = match field.presence() {
            FieldPresence::Bit { offset, bit } => {
                self.present_check(field, type_check, offset, bit)
            }
            FieldPresence::Required | FieldPresence::Zero | FieldPresence::Empty => {
                format!("{};", type_check?)
            }
        };
        let is_unsafe: bool = matches!(field.presence(), FieldPresence::Bit { .. })
            || matches!(field.layout(), FieldLayout::Tail { .. });
        Some(if is_unsafe {
            format!("unsafe {{ {check} }}")
        } else {
            check
        })
    }

    /// Gets the statement that checks the `field` with its presence bit at the `offset` and `bit`.
    ///
    /// # Note
    /// - The `type_check` checks the field when the bit is 1.
    /// - A field whose presence bit is 0 is checked to be zeros or an empty entry.
    fn present_check(
        &self,
        field: &StructFieldContext,
        type_check: Option<String>,
        offset: usize,
        bit: u8,
    ) -> String {
        let present: String = self.bit_read(Self::SUPPORT_LOCAL, "bytes", offset, bit);
        let absent: String = self.absent_check(field);
        match type_check {
            Some(check) => format!("if {present} {{ {check}; }} else {{ {absent}; }}"),
            None => format!("if !{present} {{ {absent}; }}"),
        }
    }

    /// Gets the expression that checks that the absent `field` is zeros or an empty entry.
    fn absent_check(&self, field: &StructFieldContext) -> String {
        let support: &str = Self::SUPPORT_LOCAL;
        match field.layout() {
            FieldLayout::Bytes { offset, size } => {
                format!("{support}::check_absent(bytes, {offset}, {size})?")
            }
            FieldLayout::Bit { offset, bit } => {
                format!("{support}::check_absent_bit(bytes, {offset}, {bit})?")
            }
            FieldLayout::Tail { ends, count, index } => format!(
                "{support}::check_absent_entry({})?",
                self.tail_entry_expression(ends, count, index)
            ),
        }
    }

    /// Gets the expression that checks the value of the `field`.
    ///
    /// # Note
    /// - A struct, a list, an array, a set or a map is checked by the validation of its own ref.
    fn type_check(&self, context: &StructContext, field: &StructFieldContext) -> Option<String> {
        if *field.kind() == FieldKind::Enum {
            return self.enum_check(field);
        }
        let is_nested: bool = self.is_nested_field(context, field);
        match self.validate_path(field, is_nested) {
            Some(validate) => self.ref_check(field, validate.as_str(), is_nested),
            None => self.value_check(field),
        }
    }

    /// Gets the expression that checks the enum `field`.
    ///
    /// # Note
    /// - An enum is never 0. An enum that is absent when it is 0 has no check.
    fn enum_check(&self, field: &StructFieldContext) -> Option<String> {
        match (field.presence(), field.layout()) {
            (FieldPresence::Zero, _) => None,
            (_, FieldLayout::Bytes { offset, .. }) => Some(format!(
                "{}::check_enum(bytes, {offset})?",
                Self::SUPPORT_LOCAL
            )),
            (_, FieldLayout::Bit { .. } | FieldLayout::Tail { .. }) => None,
        }
    }

    /// Gets the expression that checks the value or the string `field`.
    ///
    /// # Note
    /// - A value whose bytes are all valid has no check.
    fn value_check(&self, field: &StructFieldContext) -> Option<String> {
        let support: &str = Self::SUPPORT_LOCAL;
        match field.layout() {
            FieldLayout::Bytes { offset, .. } => {
                ValueCheck::of(field.type_tag()).map(|check: ValueCheck| {
                    let function: String = self.value_check_function(check);
                    format!("{support}::{function}(bytes, {offset})?")
                })
            }
            FieldLayout::Tail { ends, count, index } if *field.kind() == FieldKind::String => {
                Some(format!(
                    "{support}::check_utf8({})?",
                    self.tail_entry_expression(ends, count, index)
                ))
            }
            FieldLayout::Bit { .. } | FieldLayout::Tail { .. } => None,
        }
    }

    /// Gets the path of the function that validates the bytes of the `field`.
    ///
    /// # Note
    /// - The function takes the levels left for the values of the field if `is_nested`.
    /// - A value and a string have no ref, so they have no such function.
    /// - The ref of a type that doesn't count its levels has no function that takes levels.
    /// - The `Element` impl checks the levels of a type that doesn't count its levels.
    /// - The `support` module is imported in the validation.
    fn validate_path(&self, field: &StructFieldContext, is_nested: bool) -> Option<String> {
        let support: &str = Self::SUPPORT_LOCAL;
        let validate: &str = if is_nested {
            "validate_nested"
        } else {
            "validate"
        };
        match field.kind() {
            FieldKind::TypeDec { path, .. } if is_nested && !field.levels().is_counted() => Some(
                format!("<{path} as {support}::Element>::validate_nested_element"),
            ),
            FieldKind::TypeDec { ref_path, .. } => Some(format!("{ref_path}::{validate}")),
            FieldKind::List { base } => Some(format!("{support}::ListRef::<{base}>::{validate}")),
            FieldKind::Array { base, len, .. } => {
                Some(format!("{support}::ArrayRef::<{base}, {len}>::{validate}"))
            }
            FieldKind::Set { base, .. } => Some(format!("{support}::SetRef::<{base}>::{validate}")),
            FieldKind::Map { key, value, .. } => {
                Some(format!("{support}::MapRef::<{key}, {value}>::{validate}"))
            }
            FieldKind::Element { element } => Some(format!(
                "<{element} as {support}::Element>::{validate}_element"
            )),
            FieldKind::Value | FieldKind::String | FieldKind::Enum => None,
        }
    }

    /// Gets the expression that checks the bytes of the `field` with the `validate` function.
    ///
    /// # Note
    /// - The function takes the levels left for the values of the field if `is_nested`.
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
                let entry: String = self.optional_tail_entry_expression(ends, count, index);
                Some(self.optional_ref_check(entry.as_str(), validate, levels))
            }
            FieldLayout::Bytes { offset, size } => Some(format!(
                "{validate}(&bytes[{offset}..{}]{levels})?",
                offset + size
            )),
            FieldLayout::Tail { ends, count, index } => Some(format!(
                "{validate}({}{levels})?",
                self.tail_entry_expression(ends, count, index)
            )),
            FieldLayout::Bit { .. } => None,
        }
    }

    /// Gets the expression that checks the optional `entry` with the `validate` function.
    ///
    /// # Note
    /// - A field that is absent when its entry is empty is only checked when its entry isn't.
    /// - The function takes the `levels` when they aren't empty.
    fn optional_ref_check(&self, entry: &str, validate: &str, levels: &str) -> String {
        if levels.is_empty() {
            format!("{entry}.map_or(Ok(()), {validate})?")
        } else {
            format!("{entry}.map_or(Ok(()), |entry: &[u8]| {validate}(entry{levels}))?")
        }
    }

    /// Gets the unsafe call that reads the entry at the `index` of the tail.
    ///
    /// # Note
    /// - The `count` of ends of the tail are at the `ends` offset.
    /// - The `support` module is the local one.
    fn tail_entry_expression(&self, ends: usize, count: usize, index: usize) -> String {
        format!(
            "{}::read_tail_unchecked(bytes, {ends}, {count}, {index})",
            Self::SUPPORT_LOCAL
        )
    }

    /// Gets the unsafe call that reads the optional entry at the `index` of the tail.
    ///
    /// # Note
    /// - An empty entry is read as `None`.
    fn optional_tail_entry_expression(&self, ends: usize, count: usize, index: usize) -> String {
        format!(
            "{}::read_optional_tail_unchecked(bytes, {ends}, {count}, {index})",
            Self::SUPPORT_LOCAL
        )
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
    /// - The reads are unsafe calls, so the expression is one unsafe block.
    fn getter_expression(&self, field: &StructFieldContext) -> String {
        let read: String = self.read_expression(field);
        match field.presence() {
            FieldPresence::Bit { offset, bit } => format!(
                "unsafe {{ if {} {{ Some({read}) }} else {{ None }} }}",
                self.bit_read(Self::SUPPORT, "self.bytes", offset, bit)
            ),
            FieldPresence::Required | FieldPresence::Zero | FieldPresence::Empty => {
                format!("unsafe {{ {read} }}")
            }
        }
    }

    /// Gets the unsafe call that reads the `field`.
    ///
    /// # Note
    /// - A field is read as the ref of its type, through its `Element` impl.
    /// - A field that is absent when it is zeros is an optional enum, read as an `Option`.
    /// - A field that is absent when its entry is empty is read as an `Option` of its ref.
    /// - A field with a presence bit is read as its value, and the caller makes it an `Option`.
    fn read_expression(&self, field: &StructFieldContext) -> String {
        let support: &str = Self::SUPPORT;
        let value_type: &str = field.value_type();
        match field.layout() {
            FieldLayout::Bytes { offset, .. } if field.presence() == FieldPresence::Zero => {
                format!(
                    "{support}::read_value_unchecked::<Option<{value_type}>>(self.bytes, {offset})"
                )
            }
            FieldLayout::Bytes { offset, .. } => {
                format!("{support}::read_value_unchecked::<{value_type}>(self.bytes, {offset})")
            }
            FieldLayout::Bit { offset, bit } => self.bit_read(support, "self.bytes", offset, bit),
            FieldLayout::Tail { ends, count, index }
                if field.presence() == FieldPresence::Empty =>
            {
                format!(
                    "{support}::read_optional_tail_value_unchecked::<{value_type}>(self.bytes, {ends}, {count}, {index})"
                )
            }
            FieldLayout::Tail { ends, count, index } => format!(
                "{support}::read_tail_value_unchecked::<{value_type}>(self.bytes, {ends}, {count}, {index})"
            ),
        }
    }

    /// Generates the impl block with the decoding, through the native `decode_unchecked`.
    fn gen_struct_ref_decoding(&self, context: &StructContext) -> ImplBlock {
        let native: String = self.form_ident(context, Form::Native);
        self.gen_ref_decoding(
            context,
            format!("unsafe {{ super::{native}::decode_unchecked(self.bytes) }}"),
        )
    }
}
