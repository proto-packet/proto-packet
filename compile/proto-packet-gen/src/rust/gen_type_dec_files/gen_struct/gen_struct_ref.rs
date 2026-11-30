use crate::rust::{
    FieldContext, FieldKind, Form, RustGenerator, StructContext, TypeDecContext, TypedField,
};
use crate::{FieldLayout, FieldPresence};
use code_gen::rust::{
    Access, Function, ImplBlock, Receiver, RustType, Signature, Struct as RustStruct,
    StructField as RustField, Var, WithAccess, WithAttributes, WithComments, WithDerives,
    WithFunctions, WithGenerics, WithReceiver, WithResult, WithStructFields, WithVarParams,
};
use code_gen::{Block, WithStatements};
use proto_packet_tree::{GeneralType, TypeTag};

impl RustGenerator {
    //! Constants

    /// The type of the bytes of a ref.
    pub(crate) const REF_BYTES: &str = "&'a [u8]";
}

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

    /// Gets the type of the ref with the `lifetime`.
    pub(crate) fn ref_type<C>(&self, context: &C, lifetime: &str) -> RustType
    where
        C: TypeDecContext,
    {
        RustType::from(self.form_ident(context, Form::Ref)).with_generic(RustType::from(lifetime))
    }

    /// Generates the declaration.
    pub(crate) fn gen_ref_dec<C>(&self, context: &C) -> RustStruct
    where
        C: TypeDecContext,
    {
        let native: String = self.form_ident(context, Form::Native);
        let mut dec: RustStruct = RustStruct::from(self.form_ident(context, Form::Ref))
            .with_comment(format!(
                " A read-only view of an encoded [{native}](super::{native})."
            ))
            .with_generic("'a")
            .with_field(RustField::from(("bytes", Self::REF_BYTES)));
        for derive in ["Copy", "Clone", "Eq", "PartialEq", "Hash", "Debug"] {
            dec.add_derive(derive);
        }
        dec.set_access(Access::Public);
        dec
    }

    /// Generates the start of the function of a ref that validates its bytes.
    ///
    /// # Note
    /// - A type that counts its levels validates in `validate_nested`, with the levels left.
    /// - A struct, a message or a variant needs one of the levels, & each value in it has one less.
    /// - Any other type validates in `validate`, since its values fit wherever its type does.
    /// - The `io` module is imported when the validation `uses_io` for more than its levels.
    pub(crate) fn gen_ref_validate<C>(&self, context: &C, uses_io: bool) -> Function
    where
        C: TypeDecContext,
    {
        let noun: &str = context.noun();
        let io: &str = if uses_io { Self::IO_LOCAL } else { Self::IO };
        if context.levels().is_counted() {
            let mut validate: Function = Function::from(
                Signature::from("validate_nested")
                    .with_param(Var::from(("bytes", "&[u8]")))
                    .with_param(Var::from(("levels", "usize")))
                    .with_result(format!("Result<(), {}>", Self::DECODE_ERROR)),
            )
            .with_comment(format!(
                " Validates the `bytes`, with the `levels` that are left for the {noun}."
            ))
            .with_comment("")
            .with_comment(" # Errors")
            .with_comment(format!(
                " Returns an error if the `bytes` are not a valid encoding, or if the {noun} needs"
            ))
            .with_comment(" more than the `levels`.")
            .with_access(Access::Public);
            if uses_io {
                self.add_io_import(&mut validate);
            }
            validate.with_semi(format!("{io}::check_nested_levels(levels, 1)?"))
        } else {
            let mut validate: Function = self.gen_ref_validate_start();
            if uses_io {
                self.add_io_import(&mut validate);
            }
            validate
        }
    }

    /// Generates the start of the `validate` function of a ref.
    fn gen_ref_validate_start(&self) -> Function {
        Function::from(
            Signature::from("validate")
                .with_param(Var::from(("bytes", "&[u8]")))
                .with_result(format!("Result<(), {}>", Self::DECODE_ERROR)),
        )
        .with_comment(" Validates the `bytes`.")
        .with_comment("")
        .with_comment(" # Errors")
        .with_comment(" Returns an error if the `bytes` are not a valid encoding.")
        .with_access(Access::Public)
    }

    /// Generates the impl block with the validation of a ref, from the `validate` function.
    ///
    /// # Note
    /// - The `validate` function is started by [RustGenerator::gen_ref_validate].
    /// - A type that counts its levels also has `validate`, for a value that nothing holds.
    /// - A value that nothing holds has every level left.
    pub(crate) fn gen_ref_validation_block<C>(&self, context: &C, validate: Function) -> ImplBlock
    where
        C: TypeDecContext,
    {
        let mut validation: ImplBlock =
            ImplBlock::from(self.ref_type(context, "'_")).with_comment(" Validation");
        if context.levels().is_counted() {
            validation.add_function(self.gen_ref_validate_start().with_literal(format!(
                "Self::validate_nested(bytes, {}::MAX_NESTED_LEVELS)",
                Self::IO
            )));
        }
        validation.with_function(validate)
    }

    /// Generates the impl block with the validation, which the other encoded forms also use.
    ///
    /// # Note
    /// - A fixed-size struct is exactly its size.
    /// - A variable-size struct is at least its header, with a valid end list.
    /// - The unused bits are in the last byte of the bits, which is before the end list.
    fn gen_ref_validation(&self, context: &StructContext) -> ImplBlock {
        let io: &str = Self::IO_LOCAL;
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
    fn field_check(&self, context: &StructContext, field: &FieldContext) -> Option<String> {
        let io: &str = Self::IO_LOCAL;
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
                format!("{io}::check_tail_absent(bytes, {ends}, {count}, {index})?")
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
    fn type_check(&self, context: &StructContext, field: &FieldContext) -> Option<String> {
        let io: &str = Self::IO_LOCAL;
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
            (TypeTag::General(GeneralType::String), layout @ FieldLayout::Tail { .. }) => {
                Some(format!(
                    "{io}::check_utf8(unsafe {{ {} }})?",
                    self.tail_entry_expression(layout, "bytes", io)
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
    fn validate_path(&self, field: &FieldContext, is_nested: bool) -> Option<String> {
        let validate: &str = if is_nested {
            "validate_nested"
        } else {
            "validate"
        };
        match field.kind() {
            FieldKind::Struct { path, .. } if is_nested && !field.levels().is_counted() => Some(
                format!("<{path} as {}::Element>::validate_nested_element", Self::IO),
            ),
            FieldKind::Struct { ref_path, .. } => Some(format!("{ref_path}::{validate}")),
            FieldKind::List { base } => {
                Some(format!("{}::EncodedList::<{base}>::{validate}", Self::IO))
            }
            FieldKind::Array { base, len, .. } => Some(format!(
                "{}::EncodedArray::<{base}, {len}>::{validate}",
                Self::IO
            )),
            FieldKind::Map { key, value, .. } => Some(format!(
                "{}::EncodedMap::<{key}, {value}>::{validate}",
                Self::IO
            )),
            FieldKind::Element { element } => Some(format!(
                "<{element} as {}::Element>::{validate}_element",
                Self::IO
            )),
            FieldKind::Value | FieldKind::String | FieldKind::Enum => None,
        }
    }

    /// Gets the expression that checks the bytes of the `field` with the `validate` function.
    ///
    /// # Note
    /// - The function takes the levels left for the values of the field if `is_nested`.
    /// - A field that is absent when its entry is empty is only checked when its entry isn't.
    /// - The values of the field are a level below the struct.
    fn ref_check(&self, field: &FieldContext, validate: &str, is_nested: bool) -> Option<String> {
        let levels: &str = if is_nested { ", levels - 1" } else { "" };
        match field.layout() {
            FieldLayout::Tail { ends, count, index }
                if field.presence() == FieldPresence::Empty =>
            {
                let entry: String = format!(
                    "unsafe {{ {}::read_optional_tail_unchecked(bytes, {ends}, {count}, {index}) }}",
                    Self::IO_LOCAL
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
            layout @ FieldLayout::Tail { .. } => Some(format!(
                "{validate}(unsafe {{ {} }}{levels})?",
                self.tail_entry_expression(layout, "bytes", Self::IO_LOCAL)
            )),
            FieldLayout::Bit { .. } => None,
        }
    }

    /// Generates the impl block with the constructors.
    pub(crate) fn gen_ref_construction<C>(&self, context: &C) -> ImplBlock
    where
        C: TypeDecContext,
    {
        let new: Function = self
            .gen_form_new("ref", Self::REF_BYTES)
            .with_semi("Self::validate(bytes)?")
            .with_literal("Ok(Self { bytes })");
        ImplBlock::from(self.ref_type(context, "'a"))
            .with_generic("'a")
            .with_comment(" Construction")
            .with_function(new)
            .with_function(self.gen_form_new_unchecked("ref", Self::REF_BYTES))
    }

    /// Generates the equality of the ref & the native type.
    pub(crate) fn gen_ref_eq_native<C>(&self, context: &C) -> ImplBlock
    where
        C: TypeDecContext,
    {
        let native: String = self.form_ident(context, Form::Native);
        let signature: Signature = Signature::from("eq")
            .with_receiver(Receiver::Borrowed)
            .with_param(Var::from(("other", format!("&super::{native}"))))
            .with_result("bool");
        ImplBlock::from(self.ref_type(context, "'_"))
            .with_for_trait(format!("PartialEq<super::{native}>").as_str())
            .with_function(Function::from(signature).with_literal("other == self"))
    }

    /// Generates the equality of the ref & the buf.
    pub(crate) fn gen_ref_eq_buf<C>(&self, context: &C) -> ImplBlock
    where
        C: TypeDecContext,
    {
        let buf: String = self.form_ident(context, Form::Buf);
        let signature: Signature = Signature::from("eq")
            .with_receiver(Receiver::Borrowed)
            .with_param(Var::from(("other", format!("&super::{buf}"))))
            .with_result("bool");
        ImplBlock::from(self.ref_type(context, "'_"))
            .with_for_trait(format!("PartialEq<super::{buf}>").as_str())
            .with_function(Function::from(signature).with_literal("self.bytes == other.as_bytes()"))
    }

    /// Generates the impl block with the conversions.
    pub(crate) fn gen_ref_conversions<C>(&self, context: &C) -> ImplBlock
    where
        C: TypeDecContext,
    {
        let signature: Signature = Signature::from("as_bytes")
            .with_receiver(Receiver::Borrowed)
            .with_result(Self::REF_BYTES);
        let as_bytes: Function = Function::from(signature)
            .with_comment(" Gets the encoded bytes.")
            .with_attribute("must_use")
            .with_access(Access::Public)
            .with_const(true)
            .with_literal("self.bytes");
        ImplBlock::from(self.ref_type(context, "'a"))
            .with_generic("'a")
            .with_comment(" Conversions")
            .with_function(as_bytes)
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

    /// Gets the expression that reads the `field`, which is `None` if its presence bit is 0.
    ///
    /// # Note
    /// - A field that is absent when it is zeros or when its entry is empty is read as an `Option`.
    fn getter_expression(&self, field: &FieldContext) -> String {
        let read: String = self.read_expression(field, "self.bytes");
        match field.presence() {
            FieldPresence::Bit { offset, bit } => format!(
                "if unsafe {{ {}::decode_bool_bit_unchecked(self.bytes, {offset}, {bit}) }} {{ Some({read}) }} else {{ None }}",
                Self::IO
            ),
            FieldPresence::Required | FieldPresence::Zero | FieldPresence::Empty => read,
        }
    }

    /// Generates the impl block with the decoding, which the native type decodes.
    fn gen_struct_ref_decoding(&self, context: &StructContext) -> ImplBlock {
        let native: String = self.form_ident(context, Form::Native);
        self.gen_ref_decoding(
            context,
            format!("unsafe {{ super::{native}::decode_unchecked(self.bytes) }}"),
        )
    }

    /// Generates the impl block with the decoding.
    ///
    /// # Note
    /// - The `decode` expression decodes the native type.
    pub(crate) fn gen_ref_decoding<C>(&self, context: &C, decode: String) -> ImplBlock
    where
        C: TypeDecContext,
    {
        let native: String = self.form_ident(context, Form::Native);
        let signature: Signature = Signature::from("decode")
            .with_receiver(Receiver::Borrowed)
            .with_result(format!("super::{native}"));
        let decode: Function = Function::from(signature)
            .with_comment(format!(" Decodes the [{native}](super::{native})."))
            .with_access(Access::Public)
            .with_literal(decode);
        let buf: String = self.form_ident(context, Form::Buf);
        let signature: Signature = Signature::from("to_buf")
            .with_receiver(Receiver::Borrowed)
            .with_result(format!("super::{buf}"));
        let to_buf: Function = Function::from(signature)
            .with_comment(" Copies the bytes into an owned buf.")
            .with_attribute("must_use")
            .with_access(Access::Public)
            .with_literal(format!(
                "unsafe {{ super::{buf}::new_unchecked(self.bytes.to_vec()) }}"
            ));

        ImplBlock::from(self.ref_type(context, "'a"))
            .with_generic("'a")
            .with_comment(" Decoding")
            .with_function(decode)
            .with_function(to_buf)
    }
}
