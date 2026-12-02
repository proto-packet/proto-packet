use crate::rust::{
    FieldKind, Form, RustGenerator, StructBit, StructContext, StructFieldContext, TypedField,
};
use crate::{FieldLayout, FieldPresence};

impl RustGenerator {
    //! Struct Encoding

    /// Gets the statements that encode each stored part of the header to the `target`.
    ///
    /// # Note
    /// - The `value` gives what the getter of a field returns.
    /// - The statements are unsafe calls, & the `support` module is the local one.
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
        let mut statements: Vec<String> = Vec::default();
        for field in context.byte_fields() {
            statements.extend(self.encode_field_statement(
                field,
                target,
                value(field).as_str(),
                Self::SUPPORT_LOCAL,
            ));
        }
        for (index, byte) in context.bits().into_iter().enumerate() {
            let bits: Vec<String> = byte
                .into_iter()
                .map(|(bit, struct_bit): (u8, StructBit<'_>)| {
                    let is_set: String = match struct_bit {
                        StructBit::Value(field) => {
                            self.field_stored_expression(field, value(field).as_str())
                        }
                        StructBit::Presence(field) => format!("{}.is_some()", value(field)),
                    };
                    if bit == 0 {
                        format!("u8::from({is_set})")
                    } else {
                        format!("(u8::from({is_set}) << {bit})")
                    }
                })
                .collect();
            let byte: String = if bits.len() == 1 {
                bits.join("")
            } else {
                format!("({})", bits.join(" | "))
            };
            statements.push(format!(
                "{}::write_value_unchecked(&{byte}, {target}, {})",
                Self::SUPPORT_LOCAL,
                context.layout().bits_offset() + index
            ));
        }
        statements
    }

    /// Gets the expression that reads the `field` from the `bytes`.
    ///
    /// # Note
    /// - A field is read as the ref of its type, through its `Element` impl.
    /// - A field that is absent when it is zeros is an optional enum, read as an `Option`.
    /// - A field that is absent when its entry is empty is read as an `Option` of its ref.
    /// - A field with a presence bit is read as its value, & the caller makes it an `Option`.
    pub(crate) fn read_expression(&self, field: &StructFieldContext, bytes: &str) -> String {
        let io: &str = Self::SUPPORT;
        let value_type: &str = field.value_type();
        match field.layout() {
            FieldLayout::Bytes { offset, .. } if field.presence() == FieldPresence::Zero => {
                format!(
                    "unsafe {{ {io}::read_value_unchecked::<Option<{value_type}>>({bytes}, {offset}) }}"
                )
            }
            FieldLayout::Bytes { offset, .. } => format!(
                "unsafe {{ {io}::read_value_unchecked::<{value_type}>({bytes}, {offset}) }}"
            ),
            FieldLayout::Bit { offset, bit } => {
                format!("unsafe {{ {io}::decode_bool_bit_unchecked({bytes}, {offset}, {bit}) }}")
            }
            FieldLayout::Tail { ends, count, index }
                if field.presence() == FieldPresence::Empty =>
            {
                format!(
                    "unsafe {{ {io}::read_optional_tail_value_unchecked::<{value_type}>({bytes}, {ends}, {count}, {index}) }}"
                )
            }
            FieldLayout::Tail { ends, count, index } => format!(
                "unsafe {{ {io}::read_tail_value_unchecked::<{value_type}>({bytes}, {ends}, {count}, {index}) }}"
            ),
        }
    }

    /// Gets the expression of the entry at the `index` of the tail in the `bytes`.
    ///
    /// # Note
    /// - The `io` is the path of the `support` module of the runtime.
    /// - The `count` of ends of the tail are at the `ends` offset.
    pub(crate) fn tail_entry_expression(
        &self,
        bytes: &str,
        io: &str,
        ends: usize,
        count: usize,
        index: usize,
    ) -> String {
        format!("{io}::read_tail_unchecked({bytes}, {ends}, {count}, {index})")
    }

    /// Gets the unsafe call that encodes the `value` of the `field` to the `bytes`.
    ///
    /// # Note
    /// - The `value` is what the getter of the field returns.
    /// - The `io` is the path of the `support` module of the runtime.
    /// - A field in the tail can't be encoded in place, since its size can change.
    /// - An absent field is encoded as zeros. Its presence bit isn't encoded here.
    fn encode_field_statement(
        &self,
        field: &StructFieldContext,
        bytes: &str,
        value: &str,
        io: &str,
    ) -> Option<String> {
        match field.layout() {
            FieldLayout::Bytes { offset, .. } => Some(format!(
                "{io}::{}({}, {bytes}, {offset})",
                self.write_function(field),
                self.source_expression(field, value)
            )),
            FieldLayout::Bit { offset, bit } => Some(format!(
                "{io}::encode_bool_bit_unchecked({}, {bytes}, {offset}, {bit})",
                self.field_stored_expression(field, value)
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

    /// Gets the unsafe calls that set the `field` in the header of the `bytes` to the `value`.
    ///
    /// # Note
    /// - The `value` is what the getter of the field returns.
    /// - The `io` is the path of the `support` module of the runtime.
    /// - An absent field is set to zeros, & its presence bit is set too if it has one.
    /// - A field in the tail has no calls, since it can't be set in place.
    pub(crate) fn setter_statements(
        &self,
        field: &StructFieldContext,
        bytes: &str,
        value: &str,
        io: &str,
    ) -> Vec<String> {
        let mut statements: Vec<String> = Vec::default();
        if let Some(encode) = self.encode_field_statement(field, bytes, value, io) {
            statements.push(encode);
            if let FieldPresence::Bit { offset, bit } = field.presence() {
                statements.push(self.presence_bit_write(bytes, value, io, offset, bit));
            }
        }
        statements
    }

    /// Gets the unsafe call that sets the presence bit at the `offset` & the `bit` of the `bytes`.
    ///
    /// # Note
    /// - The `value` is the optional value of the field, & the `io` is the path of the module.
    pub(crate) fn presence_bit_write(
        &self,
        bytes: &str,
        value: &str,
        io: &str,
        offset: usize,
        bit: u8,
    ) -> String {
        format!("{io}::encode_bool_bit_unchecked({value}.is_some(), {bytes}, {offset}, {bit})")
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

    /// Gets the receiver of a method call on the `value`, without its borrow.
    ///
    /// # Note
    /// - A borrowed value would be the borrow of the call, since a method call binds tighter.
    pub(crate) fn method_receiver<'a>(&self, value: &'a str) -> &'a str {
        value.strip_prefix('&').unwrap_or(value)
    }

    /// Gets the expression that owns the `value` a getter of a ref returned for the `field`.
    pub(crate) fn field_owned_expression<F>(&self, field: &F, value: &str) -> String
    where
        F: TypedField,
    {
        match (field.kind(), field.is_optional()) {
            (FieldKind::Value | FieldKind::Enum, _) => value.to_string(),
            (FieldKind::String, false) => format!("{value}.to_string()"),
            (FieldKind::String, true) => format!("{value}.map(str::to_string)"),
            (
                FieldKind::TypeDec { .. }
                | FieldKind::List { .. }
                | FieldKind::Set { .. }
                | FieldKind::Map { .. }
                | FieldKind::Array { .. },
                false,
            ) => format!("{value}.decode()"),
            (
                FieldKind::TypeDec { .. }
                | FieldKind::List { .. }
                | FieldKind::Set { .. }
                | FieldKind::Map { .. }
                | FieldKind::Array { .. },
                true,
            ) => format!(
                "{value}.map(|value: {}| value.decode())",
                self.field_value_getter_type(field, Form::Ref, "'_")
            ),
            (FieldKind::Element { element }, false) => {
                format!(
                    "<{element} as {}::Element>::decode_element({value})",
                    Self::IO
                )
            }
            (FieldKind::Element { element }, true) => {
                format!(
                    "{value}.map(<{element} as {}::Element>::decode_element)",
                    Self::IO
                )
            }
        }
    }
}
