use crate::rust::{
    FieldKind, RustGenerator, StructBit, StructContext, StructFieldContext, TypedField,
};
use crate::{FieldLayout, FieldPresence};
use proto_packet_tree::{FloatType, GeneralType, IntegerType, TimeType, TypeTag};

impl RustGenerator {
    //! Struct Encoding

    /// Gets the statements that encode each stored part of the header to the `target`.
    ///
    /// # Note
    /// - The `value` gives what the getter of a field returns.
    /// - The statements are unsafe calls, & the `io` module is the local one.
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
                Self::IO_LOCAL,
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
            statements.push(format!(
                "{}::encode_u8_unchecked({}, {target}, {})",
                Self::IO_LOCAL,
                bits.join(" | "),
                context.layout().bits_offset() + index
            ));
        }
        statements
    }

    /// Gets the expression that reads the `field` from the `bytes`.
    ///
    /// # Note
    /// - A struct, a list, an array or a map is read as a ref of its header bytes or tail entry.
    /// - An optional value is read through its `Element` impl.
    /// - A field that is absent when it is zeros is an optional enum, which is read as an `Option`.
    /// - A field that is absent when its entry is empty is read as an `Option` of its ref.
    /// - A field with a presence bit is read as its value, which the caller makes an `Option`.
    pub(crate) fn read_expression(&self, field: &StructFieldContext, bytes: &str) -> String {
        let new_unchecked: Option<String> = match field.kind() {
            FieldKind::Struct { ref_path, .. } => Some(format!("{ref_path}::new_unchecked")),
            FieldKind::Array { .. } => Some(format!("{}::EncodedArray::new_unchecked", Self::IO)),
            FieldKind::List { .. } => Some(format!("{}::EncodedList::new_unchecked", Self::IO)),
            FieldKind::Map { .. } => Some(format!("{}::EncodedMap::new_unchecked", Self::IO)),
            FieldKind::Element { element } => Some(format!(
                "<{element} as {}::Element>::read_element_unchecked",
                Self::IO
            )),
            FieldKind::Value | FieldKind::String | FieldKind::Enum => None,
        };
        match (field.layout(), new_unchecked) {
            (FieldLayout::Bytes { offset, .. }, None)
                if field.presence() == FieldPresence::Zero =>
            {
                format!(
                    "unsafe {{ {}::decode_optional_enum_unchecked({bytes}, {offset}) }}",
                    Self::IO
                )
            }
            (FieldLayout::Tail { ends, count, index }, Some(new_unchecked))
                if field.presence() == FieldPresence::Empty =>
            {
                format!(
                    "unsafe {{ {}::read_optional_tail_unchecked({bytes}, {ends}, {count}, {index}) }}.map(|entry: &[u8]| unsafe {{ {new_unchecked}(entry) }})",
                    Self::IO
                )
            }
            (FieldLayout::Bytes { offset, size }, Some(new_unchecked)) => format!(
                "unsafe {{ {new_unchecked}({bytes}.get_unchecked({offset}..{})) }}",
                offset + size
            ),
            (FieldLayout::Bytes { offset, .. }, None) => format!(
                "unsafe {{ {}::decode_{}_unchecked({bytes}, {offset}) }}",
                Self::IO,
                self.io_name(field)
            ),
            (FieldLayout::Bit { offset, bit }, _) => format!(
                "unsafe {{ {}::decode_bool_bit_unchecked({bytes}, {offset}, {bit}) }}",
                Self::IO
            ),
            (layout @ FieldLayout::Tail { .. }, Some(new_unchecked)) => format!(
                "unsafe {{ {new_unchecked}({}) }}",
                self.tail_entry_expression(layout, bytes, Self::IO)
            ),
            (FieldLayout::Tail { ends, count, index }, None) => format!(
                "unsafe {{ {}::read_{}_unchecked({bytes}, {ends}, {count}, {index}) }}",
                Self::IO,
                self.io_name(field)
            ),
        }
    }

    /// Gets the expression of the entry of the tail with the `layout` in the `bytes`.
    ///
    /// # Note
    /// - The `io` is the path of the `io` module of the runtime.
    /// - A field in the header has no entry, so its expression is the `bytes`.
    pub(crate) fn tail_entry_expression(
        &self,
        layout: FieldLayout,
        bytes: &str,
        io: &str,
    ) -> String {
        match layout {
            FieldLayout::Tail { ends, count, index } => {
                format!("{io}::read_tail_unchecked({bytes}, {ends}, {count}, {index})")
            }
            FieldLayout::Bytes { .. } | FieldLayout::Bit { .. } => bytes.to_string(),
        }
    }

    /// Gets the unsafe call that encodes the `value` of the `field` to the `bytes`.
    ///
    /// # Note
    /// - The `value` is what the getter of the field returns.
    /// - The `io` is the path of the `io` module of the runtime.
    /// - A field in the tail can't be encoded in place, since its size can change.
    /// - A struct in the header encodes itself.
    /// - An absent field is encoded as zeros. Its presence bit isn't encoded here.
    fn encode_field_statement(
        &self,
        field: &StructFieldContext,
        bytes: &str,
        value: &str,
        io: &str,
    ) -> Option<String> {
        match (field.layout(), field.kind()) {
            (FieldLayout::Bytes { offset, size }, FieldKind::Struct { .. })
                if !field.is_optional() =>
            {
                Some(format!(
                    "{}.encode_to_slice_unchecked({bytes}.get_unchecked_mut({offset}..{}))",
                    self.method_receiver(value),
                    offset + size
                ))
            }
            (
                FieldLayout::Bytes { offset, size },
                FieldKind::Struct { .. } | FieldKind::Element { .. },
            ) => Some(format!(
                "{io}::encode_value_unchecked({}, {bytes}, {offset}, {size})",
                self.field_some_expression(field, value)
            )),
            (FieldLayout::Bytes { offset, size }, FieldKind::Array { .. }) => Some(format!(
                "{io}::encode_array_unchecked({}, {bytes}, {offset}, {size})",
                self.field_some_expression(field, value)
            )),
            (FieldLayout::Bytes { offset, .. }, FieldKind::Enum) if field.is_optional() => Some(
                format!("{io}::encode_optional_enum_unchecked({value}, {bytes}, {offset})"),
            ),
            (FieldLayout::Bytes { offset, .. }, _) => Some(format!(
                "{io}::encode_{}_unchecked({}, {bytes}, {offset})",
                self.io_name(field),
                self.field_stored_expression(field, value)
            )),
            (FieldLayout::Bit { offset, bit }, _) => Some(format!(
                "{io}::encode_bool_bit_unchecked({}, {bytes}, {offset}, {bit})",
                self.field_stored_expression(field, value)
            )),
            (FieldLayout::Tail { .. }, _) => None,
        }
    }

    /// Gets the unsafe calls that set the `field` in the header of the `bytes` to the `value`.
    ///
    /// # Note
    /// - The `value` is what the getter of the field returns.
    /// - The `io` is the path of the `io` module of the runtime.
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
                statements.push(format!(
                    "{io}::encode_bool_bit_unchecked({value}.is_some(), {bytes}, {offset}, {bit})"
                ));
            }
        }
        statements
    }

    /// Gets the expression of the `value` a getter of the `field` returned, as it is stored.
    ///
    /// # Note
    /// - An absent value is stored as its default, which is zeros.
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

    /// Gets the expression of the `value` a getter of the `field` returned, as an `Option`.
    pub(crate) fn field_some_expression(&self, field: &StructFieldContext, value: &str) -> String {
        if field.is_optional() {
            value.to_string()
        } else {
            format!("Some({value})")
        }
    }

    /// Gets the receiver of a method call on the `value`, which a method call borrows itself.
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
                FieldKind::Struct { .. }
                | FieldKind::List { .. }
                | FieldKind::Map { .. }
                | FieldKind::Array { .. },
                false,
            ) => format!("{value}.decode()"),
            (
                FieldKind::Struct { .. }
                | FieldKind::List { .. }
                | FieldKind::Map { .. }
                | FieldKind::Array { .. },
                true,
            ) => format!("{value}.map(|value| value.decode())"),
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

    /// Gets the name of the type of the `field` in the names of the runtime's functions.
    ///
    /// # Note
    /// - A struct has functions of its own, which take more than a value does.
    /// - An enum & a struct are both named types, so an enum is told apart by its kind.
    pub(crate) fn io_name(&self, field: &StructFieldContext) -> &'static str {
        if *field.kind() == FieldKind::Enum {
            return "enum";
        }
        match field.type_tag() {
            TypeTag::General(general) => self.io_general_name(*general),
            TypeTag::Integer(integer) => IntegerType::name(*integer),
            TypeTag::Float(float) => FloatType::name(*float),
            TypeTag::Time(time) => TimeType::name(*time),
            TypeTag::Named(_) => "struct",
            TypeTag::List { .. } => "list",
            TypeTag::Array { .. } => "array",
            TypeTag::Map { .. } => "map",
            TypeTag::Option { .. } => "optional",
        }
    }

    /// Gets the name of the `general` type in the names of the runtime's functions.
    ///
    /// # Note
    /// - A `bool` in whole bytes is a `bool` byte.
    fn io_general_name(&self, general: GeneralType) -> &'static str {
        match general {
            GeneralType::Boolean => "bool_byte",
            GeneralType::Uuid
            | GeneralType::Character
            | GeneralType::String
            | GeneralType::Bitset => general.name(),
        }
    }
}
