use crate::rust::{
    FieldKind, RustGenerator, StructContext, StructFieldContext, TypeDecContext, TypedField,
};
use crate::{FieldLayout, StructBit};

impl RustGenerator {
    //! Struct Encoding

    /// Gets the statements that encode each stored part of the header to the `target`.
    ///
    /// # Note
    /// - The `value` gives what the getter of a field returns.
    /// - The statements are unsafe calls, and the `support` module is the local one.
    /// - Every byte of the bits is encoded whole, so the `target` is never read.
    /// - An absent field is encoded as zeros, with its presence bit as 0.
    pub(crate) fn encode_statements<F>(
        &self,
        context: &StructContext,
        target: &str,
        value: F,
    ) -> Vec<String>
    where
        F: Fn(&StructFieldContext) -> String,
    {
        let mut statements: Vec<String> = context
            .byte_fields()
            .filter_map(|field: &StructFieldContext| {
                let value: String = value(field);
                self.encode_field_statement(field, target, value.as_str(), Self::SUPPORT_LOCAL)
            })
            .collect();
        for (index, bits) in context.layout().bits().into_iter().enumerate() {
            let offset: usize = context.layout().bits_offset() + index;
            statements.push(self.encode_bits_statement(context, bits, target, offset, &value));
        }
        statements
    }

    /// Gets the unsafe call that encodes the `bits` of a byte to the `target` at the `offset`.
    ///
    /// # Note
    /// - The `value` gives what the getter of a field returns.
    fn encode_bits_statement<F>(
        &self,
        context: &StructContext,
        bits: Vec<StructBit>,
        target: &str,
        offset: usize,
        value: &F,
    ) -> String
    where
        F: Fn(&StructFieldContext) -> String,
    {
        let terms: Vec<String> = bits
            .into_iter()
            .map(|bit: StructBit| self.bit_term(context, bit, value))
            .collect();
        let byte: String = if terms.len() == 1 {
            terms.join("")
        } else {
            format!("({})", terms.join(" | "))
        };
        format!(
            "{}::write_value_unchecked(&{byte}, {target}, {offset})",
            Self::SUPPORT_LOCAL
        )
    }

    /// Gets the term of the `struct_bit` of the struct of the `context`.
    ///
    /// # Note
    /// - The `value` gives what the getter of a field returns.
    fn bit_term<F>(&self, context: &StructContext, struct_bit: StructBit, value: &F) -> String
    where
        F: Fn(&StructFieldContext) -> String,
    {
        let field: &StructFieldContext = &context.fields()[struct_bit.field()];
        let is_set: String = if struct_bit.is_presence() {
            format!("{}.is_some()", value(field))
        } else {
            self.field_stored_expression(field, value(field).as_str())
        };
        match struct_bit.bit() {
            0 => format!("u8::from({is_set})"),
            bit => format!("(u8::from({is_set}) << {bit})"),
        }
    }

    /// Gets the unsafe call that reads the bit at the `offset` and the `bit` of the `bytes`.
    ///
    /// # Note
    /// - The `support` is the path of the runtime `support` module.
    pub(crate) fn bit_read(&self, support: &str, bytes: &str, offset: usize, bit: u8) -> String {
        format!("{support}::decode_bool_bit_unchecked({bytes}, {offset}, {bit})")
    }

    /// Gets the unsafe call that writes the `is_set` bit at the `offset` and `bit` of the `bytes`.
    ///
    /// # Note
    /// - The `support` is the path of the runtime `support` module.
    pub(crate) fn bit_write(
        &self,
        support: &str,
        is_set: &str,
        bytes: &str,
        offset: usize,
        bit: u8,
    ) -> String {
        format!("{support}::encode_bool_bit_unchecked({is_set}, {bytes}, {offset}, {bit})")
    }

    /// Gets the unsafe call that encodes the `value` of the `field` to the `bytes`.
    ///
    /// # Note
    /// - The `value` is what the getter of the field returns.
    /// - The `support` is the path of the runtime `support` module.
    /// - A field in the tail can't be encoded in place, since its size can change.
    /// - An absent field is encoded as zeros. Its presence bit isn't encoded here.
    pub(crate) fn encode_field_statement(
        &self,
        field: &StructFieldContext,
        bytes: &str,
        value: &str,
        support: &str,
    ) -> Option<String> {
        match field.layout() {
            FieldLayout::Bytes { offset, .. } => Some(format!(
                "{support}::{}({}, {bytes}, {offset})",
                self.write_function(field),
                self.source_expression(field, value)
            )),
            FieldLayout::Bit { offset, bit } => Some(self.bit_write(
                support,
                self.field_stored_expression(field, value).as_str(),
                bytes,
                offset,
                bit,
            )),
            FieldLayout::Tail { .. } => None,
        }
    }

    /// Gets the name of the runtime function that writes the value of the `field` at an offset.
    pub(crate) fn write_function<F>(&self, field: &F) -> &'static str
    where
        F: TypedField,
    {
        if field.is_optional() {
            "write_optional_value_unchecked"
        } else {
            "write_value_unchecked"
        }
    }

    /// Gets the `value` a getter of the `field` returns, as a borrow of its source.
    ///
    /// # Note
    /// - A number or an enum is returned by value, so it is borrowed here.
    /// - Any other value is returned as a borrow already.
    /// - An optional value is an `Option` of the borrow.
    pub(crate) fn source_expression<F>(&self, field: &F, value: &str) -> String
    where
        F: TypedField,
    {
        match (field.kind(), field.is_optional()) {
            (FieldKind::Value | FieldKind::Enum, false) => format!("&{value}"),
            (FieldKind::Value | FieldKind::Enum, true) => format!("{value}.as_ref()"),
            _ => value.to_string(),
        }
    }

    /// Gets the unsafe call that sets the presence bit at the `offset` and the `bit` of the
    /// `bytes`.
    ///
    /// # Note
    /// - The `value` is the optional value of the field, and the `support` is the path of the
    ///   module.
    pub(crate) fn presence_bit_write(
        &self,
        bytes: &str,
        value: &str,
        support: &str,
        offset: usize,
        bit: u8,
    ) -> String {
        self.bit_write(
            support,
            format!("{value}.is_some()").as_str(),
            bytes,
            offset,
            bit,
        )
    }

    /// Gets the expression of the `value` a getter of the `field` returned, as it is stored.
    ///
    /// # Note
    /// - An absent value is stored as zeros, its default.
    pub(crate) fn field_stored_expression(
        &self,
        field: &StructFieldContext,
        value: &str,
    ) -> String {
        if field.is_optional() {
            format!("{value}.unwrap_or_default()")
        } else {
            value.to_string()
        }
    }
}
