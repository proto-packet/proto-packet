use crate::rust::{
    FieldKind, MessageContext, RustGenerator, StructContext, StructFieldContext, TypeDecContext,
    TypedField,
};
use crate::{FieldLayout, FieldPresence};
use code_gen::WithStatements;
use code_gen::rust::{
    Access, Function, Receiver, Signature, Var, WithAccess, WithComments, WithReceiver, WithResult,
    WithVarParams,
};
use proto_packet_tree::{GeneralType, TypeTag};

/// How an element setter writes its whole field again.
#[must_use]
#[derive(Copy, Clone, Debug)]
struct Rewrite<'a> {
    /// The word for the type of the field in a comment. (ex: `struct`)
    noun: &'a str,

    /// The expression that gets the encoding of the field.
    bytes: &'a str,

    /// The expression that sets the field to the `encoded` bytes.
    set: &'a str,
}

/// A fixed-size array of the header of a struct.
#[must_use]
#[derive(Copy, Clone, Debug)]
struct HeaderArray<'a> {
    field: &'a StructFieldContext,
    base: &'a str,
    len: u32,
    offset: usize,
}

impl RustGenerator {
    //! Element Setters

    /// Generates the element setters of the list, array, set or map `field` of a native type.
    ///
    /// # Note
    /// - The setters set the elements in place.
    /// - An absent field has no elements, & a set or a map that is absent gets its first one.
    pub(crate) fn gen_native_element_setters<F>(&self, field: &F) -> Vec<Function>
    where
        F: TypedField,
    {
        let setters: Vec<Function> = match field.kind() {
            FieldKind::List { base } | FieldKind::Array { base, .. } => {
                vec![self.native_element_setter(field, base)]
            }
            FieldKind::Set { base, .. } => vec![
                self.native_element_adder(field, base),
                self.native_element_remover(field, base),
            ],
            FieldKind::Map { key, value, .. } => vec![
                self.native_entry_setter(field, key, value),
                self.native_entry_remover(field, key, value),
            ],
            FieldKind::Value
            | FieldKind::String
            | FieldKind::Enum
            | FieldKind::TypeDec { .. }
            | FieldKind::Element { .. } => Vec::default(),
        };
        self.with_field_deprecated(field, setters)
    }

    /// Adds the `deprecated` attribute to the `functions` of the `field`, if it is deprecated.
    fn with_field_deprecated<F>(&self, field: &F, functions: Vec<Function>) -> Vec<Function>
    where
        F: TypedField,
    {
        functions
            .into_iter()
            .map(|function: Function| self.with_deprecated(function, field.is_deprecated()))
            .collect()
    }

    /// Generates the setter of an element of the list or the array `field` of a native type.
    ///
    /// # Note
    /// - The elements have the `base` Rust type.
    fn native_element_setter<F>(&self, field: &F, base: &str) -> Function
    where
        F: TypedField,
    {
        let elements: String = self.native_mut_expression(field);
        Function::from(
            Signature::from(self.element_setter_ident(field))
                .with_receiver(Receiver::BorrowedMut)
                .with_param(Var::from(("index", "usize")))
                .with_param(Var::from(("value", base)))
                .with_result(format!("Option<{base}>")),
        )
        .with_comment(format!(
            " Sets the element at the `index` of the `{}` field. Returns the previous element.",
            field.name()
        ))
        .with_comment("")
        .with_comment(
            " An `index` past the last element returns `None` & leaves the field as it is.",
        )
        .with_access(Access::Public)
        .with_semi(format!(
            "let element: &mut {base} = {elements}.get_mut(index)?"
        ))
        .with_literal("Some(std::mem::replace(element, value))")
    }

    /// Gets the expression of the `field` of a native type, borrowed to change it.
    ///
    /// # Note
    /// - The expression is in a function that returns an `Option`, so an absent field returns.
    fn native_mut_expression<F>(&self, field: &F) -> String
    where
        F: TypedField,
    {
        if field.is_optional() {
            format!("self.{}.as_mut()?", field.ident())
        } else {
            format!("self.{}", field.ident())
        }
    }

    /// Generates the setter of an entry of the map `field` of a native type.
    ///
    /// # Note
    /// - The `key` & the `value` are the Rust types of the map.
    fn native_entry_setter<F>(&self, field: &F, key: &str, value: &str) -> Function
    where
        F: TypedField,
    {
        Function::from(
            Signature::from(self.element_setter_ident(field))
                .with_receiver(Receiver::BorrowedMut)
                .with_param(Var::from(("key", key)))
                .with_param(Var::from(("value", value)))
                .with_result(format!("Option<{value}>")),
        )
        .with_comment(format!(
            " Sets the value of the `key` of the `{}` field. Returns the previous value.",
            field.name()
        ))
        .with_access(Access::Public)
        .with_literal(if field.is_optional() {
            format!(
                "self.{}.get_or_insert_default().insert(key, value)",
                field.ident()
            )
        } else {
            format!("self.{}.insert(key, value)", field.ident())
        })
    }

    /// Generates the remover of an entry of the map `field` of a native type.
    ///
    /// # Note
    /// - The `key` & the `value` are the Rust types of the map.
    fn native_entry_remover<F>(&self, field: &F, key: &str, value: &str) -> Function
    where
        F: TypedField,
    {
        Function::from(
            Signature::from(self.entry_remover_ident(field))
                .with_receiver(Receiver::BorrowedMut)
                .with_param(Var::from(("key", format!("&{key}"))))
                .with_result(format!("Option<{value}>")),
        )
        .with_comment(format!(
            " Removes the entry of the `key` from the `{}` field. Returns its value.",
            field.name()
        ))
        .with_access(Access::Public)
        .with_literal(format!("{}.remove(key)", self.native_mut_expression(field)))
    }

    /// Generates the adder of an element of the set `field` of a native type.
    ///
    /// # Note
    /// - The elements have the `base` Rust type.
    fn native_element_adder<F>(&self, field: &F, base: &str) -> Function
    where
        F: TypedField,
    {
        Function::from(
            Signature::from(self.element_setter_ident(field))
                .with_receiver(Receiver::BorrowedMut)
                .with_param(Var::from(("value", base)))
                .with_result("bool"),
        )
        .with_comment(format!(
            " Adds the `value` to the `{}` field. Returns if it wasn't in the set.",
            field.name()
        ))
        .with_access(Access::Public)
        .with_literal(if field.is_optional() {
            format!(
                "self.{}.get_or_insert_default().insert(value)",
                field.ident()
            )
        } else {
            format!("self.{}.insert(value)", field.ident())
        })
    }

    /// Generates the remover of an element of the set `field` of a native type.
    ///
    /// # Note
    /// - The elements have the `base` Rust type.
    fn native_element_remover<F>(&self, field: &F, base: &str) -> Function
    where
        F: TypedField,
    {
        Function::from(
            Signature::from(self.element_remover_ident(field))
                .with_receiver(Receiver::BorrowedMut)
                .with_param(Var::from(("value", format!("&{base}"))))
                .with_result("bool"),
        )
        .with_comment(format!(
            " Removes the `value` from the `{}` field. Returns if it was in the set.",
            field.name()
        ))
        .with_access(Access::Public)
        .with_literal(if field.is_optional() {
            format!(
                "self.{}.as_mut().is_some_and(|set| set.remove(value))",
                field.ident()
            )
        } else {
            format!("self.{}.remove(value)", field.ident())
        })
    }

    /// Generates the setters of the elements of the fixed-size arrays of a struct mut.
    ///
    /// # Note
    /// - The setters set an element in place.
    /// - An element of a fixed-size array of the header can't be too deep.
    /// - The compiler rejects a struct whose fixed-size fields can be too deep.
    pub(crate) fn gen_mut_element_setters(&self, context: &StructContext) -> Vec<Function> {
        self.header_arrays(context)
            .into_iter()
            .map(|array: HeaderArray<'_>| {
                let (base, len, offset): (&str, u32, usize) = (array.base, array.len, array.offset);
                let mut setter: Function = self.array_element_setter(array);
                if let FieldPresence::Bit { offset, bit } = array.field.presence() {
                    setter.add_literal(format!(
                        "if !unsafe {{ {}::decode_bool_bit_unchecked(self.bytes, {offset}, {bit}) }} {{ return Err({}::IndexOutOfRange); }}",
                        Self::SUPPORT,
                        Self::ERROR
                    ));
                }
                setter.with_literal(format!(
                    "unsafe {{ {}::set_array_element_unchecked::<{base}, {len}>(self.bytes, {offset}, index, value) }}",
                    Self::SUPPORT
                ))
            })
            .collect()
    }

    /// Generates the setters of the elements of the fixed-size arrays of a struct view mut.
    pub(crate) fn gen_view_mut_element_setters(&self, context: &StructContext) -> Vec<Function> {
        self.header_arrays(context)
            .into_iter()
            .map(|array: HeaderArray<'_>| {
                let setter: String = self.element_setter_ident(array.field);
                self.array_element_setter(array).with_literal(format!(
                    "match self {{ Self::{}(native) => native.{setter}(index, value).map(drop).ok_or({}::IndexOutOfRange), Self::{}(encoded) => encoded.{setter}(index, value), }}",
                    Self::VIEW_NATIVE,
                    Self::ERROR,
                    Self::VIEW_ENCODED,
                ))
            })
            .collect()
    }

    /// Generates the setters of the elements of the lists, the arrays & the maps of a struct buf.
    ///
    /// # Note
    /// - An element of a fixed-size array of the header is set in place, through the mut.
    /// - An element of a tail field is set by writing the field again, with its other elements.
    /// - A buf is a struct that nothing holds, so the element is a level below the first.
    /// - An absent field has no elements, & a map that is absent gets its first entry.
    pub(crate) fn gen_buf_element_setters(&self, context: &StructContext) -> Vec<Function> {
        let mut setters: Vec<Function> = self
            .header_arrays(context)
            .into_iter()
            .map(|array: HeaderArray<'_>| {
                let setter: String = self.element_setter_ident(array.field);
                self.array_element_setter(array)
                    .with_literal(format!("self.as_mut().{setter}(index, value)"))
            })
            .collect();
        for field in context.tail_fields() {
            let FieldLayout::Tail { ends, count, index } = field.layout() else {
                continue;
            };
            let (bytes, set): (String, String) = match field.presence() {
                FieldPresence::Bit { offset, bit } => (
                    self.optional_field_bytes(field),
                    format!(
                        "unsafe {{ {}::set_present_tail_unchecked(&mut self.bytes, {ends}, {count}, {index}, {offset}, {bit}, &encoded) }}",
                        Self::SUPPORT
                    ),
                ),
                FieldPresence::Required | FieldPresence::Zero | FieldPresence::Empty => (
                    format!("self.as_ref().{}().as_bytes()", self.getter_ident(field)),
                    format!(
                        "unsafe {{ {}::set_tail_unchecked(&mut self.bytes, {ends}, {count}, {index}, &encoded) }}",
                        Self::SUPPORT
                    ),
                ),
            };
            let rewrite: Rewrite<'_> = Rewrite {
                noun: "struct",
                bytes: &bytes,
                set: &set,
            };
            setters.extend(self.rewritten_element_setters(field, &rewrite));
        }
        setters
    }

    /// Generates the element setters of the list, array & map fields of a message buf.
    ///
    /// # Note
    /// - An element is set by writing the field again, from the encodings of its other elements.
    /// - A buf is a message that nothing holds, so the element is a level below the first.
    /// - An absent field has no elements, & a map that is absent gets its first entry.
    pub(crate) fn gen_message_buf_element_setters(
        &self,
        context: &MessageContext,
    ) -> Vec<Function> {
        let mut setters: Vec<Function> = Vec::default();
        for field in context.fields() {
            let bytes: String = self.optional_field_bytes(field);
            let set: String = format!(
                "unsafe {{ {}::set_field_value_unchecked(&mut self.bytes, {}, Some(&encoded)) }}",
                Self::SUPPORT,
                self.tag_number_expression(field.tag_number())
            );
            let rewrite: Rewrite<'_> = Rewrite {
                noun: "message",
                bytes: &bytes,
                set: &set,
            };
            setters.extend(self.rewritten_element_setters(field, &rewrite));
        }
        setters
    }

    /// Gets the expression that gets the encoding of the optional `field` of a buf.
    ///
    /// # Note
    /// - An absent list or map is encoded as empty.
    /// - An absent array has no encoding, so setting one of its elements fails.
    fn optional_field_bytes<F>(&self, field: &F) -> String
    where
        F: TypedField,
    {
        let getter: String = format!("self.as_ref().{}()", self.getter_ident(field));
        match field.kind() {
            FieldKind::Array { .. } => format!(
                "{getter}.ok_or({}::IndexOutOfRange)?.as_bytes()",
                Self::ERROR
            ),
            _ => format!("match {getter} {{ Some(value) => value.as_bytes(), None => &[] }}"),
        }
    }

    /// Gets the fixed-size arrays of the header of the struct.
    fn header_arrays<'a>(&self, context: &'a StructContext) -> Vec<HeaderArray<'a>> {
        context
            .header_fields()
            .into_iter()
            .filter_map(
                |field: &StructFieldContext| match (field.layout(), field.kind()) {
                    (FieldLayout::Bytes { offset, .. }, FieldKind::Array { base, len, .. }) => {
                        Some(HeaderArray {
                            field,
                            base: base.as_str(),
                            len: *len,
                            offset,
                        })
                    }
                    _ => None,
                },
            )
            .collect()
    }

    /// Creates the setter of an element of the header `array`.
    ///
    /// # Note
    /// - The setter takes the element by value, as the base Rust type.
    fn array_element_setter(&self, array: HeaderArray<'_>) -> Function {
        let setter: Function = Function::from(
            Signature::from(self.element_setter_ident(array.field))
                .with_receiver(Receiver::BorrowedMut)
                .with_param(Var::from(("index", "usize")))
                .with_param(Var::from(("value", array.base)))
                .with_result(format!("Result<(), {}>", Self::ERROR)),
        )
        .with_comment(format!(
            " Sets the element at the `index` of the `{}` field, in place.",
            array.field.name()
        ))
        .with_comment("")
        .with_comment(" # Errors")
        .with_comment(" Returns an error if the `index` is past the last element.")
        .with_access(Access::Public);
        self.with_deprecated(setter, array.field.is_deprecated())
    }

    /// Generates the setters of the elements of the list, the array, the set or the map `field`.
    ///
    /// # Note
    /// - The setters write the whole field again, as the `rewrite` says.
    fn rewritten_element_setters<F>(&self, field: &F, rewrite: &Rewrite<'_>) -> Vec<Function>
    where
        F: TypedField,
    {
        let setters: Vec<Function> = match (field.type_tag(), field.kind()) {
            (TypeTag::List { base: tag }, FieldKind::List { base })
            | (TypeTag::Array { base: tag, .. }, FieldKind::Array { base, .. }) => {
                vec![self.rewritten_list_setter(field, rewrite, tag, base)]
            }
            (TypeTag::Set { .. }, FieldKind::Set { base, .. }) => vec![
                self.rewritten_set_adder(field, rewrite, base),
                self.rewritten_set_remover(field, rewrite, base),
            ],
            (TypeTag::Map { value: tag, .. }, FieldKind::Map { key, value, .. }) => vec![
                self.rewritten_map_setter(field, rewrite, tag, key, value),
                self.rewritten_map_remover(field, rewrite, key, value),
            ],
            _ => Vec::default(),
        };
        self.with_field_deprecated(field, setters)
    }

    /// Generates the setter of an element of the list or the array `field`.
    ///
    /// # Note
    /// - The elements have the `tag` type & the `base` Rust type.
    fn rewritten_list_setter<F>(
        &self,
        field: &F,
        rewrite: &Rewrite<'_>,
        tag: &TypeTag,
        base: &str,
    ) -> Function
    where
        F: TypedField,
    {
        let (param, value): (String, &str) = self.element_param(tag, base);
        let function: String = match field.type_tag() {
            TypeTag::Array { len, .. } => {
                format!("array_with_element_unchecked::<{base}, {len}, _>")
            }
            _ => format!("list_with_element_unchecked::<{base}, _>"),
        };
        let (io, bytes, noun): (&str, &str, &str) = (Self::SUPPORT, rewrite.bytes, rewrite.noun);
        Function::from(
            Signature::from(self.element_setter_ident(field))
                .with_receiver(Receiver::BorrowedMut)
                .with_param(Var::from(("index", "usize")))
                .with_param(Var::from(("value", param)))
                .with_result(format!("Result<(), {}>", Self::ERROR)),
        )
        .with_comment(format!(
            " Sets the element at the `index` of the `{}` field.",
            field.name()
        ))
        .with_comment("")
        .with_comment(" # Errors")
        .with_comment(" Returns an error if the `index` is past the last element.")
        .with_comment(" Returns an error if the element can't be encoded or has too many levels.")
        .with_comment(format!(
            " Returns an error if the {noun} would be too large."
        ))
        .with_access(Access::Public)
        .with_semi(format!(
            "let encoded: Vec<u8> = unsafe {{ {io}::{function}({bytes}, index, {value}) }}?"
        ))
        .with_literal(rewrite.set)
    }

    /// Generates the setter of an entry of the map `field`.
    ///
    /// # Note
    /// - The values have the `tag` type, & the `key` & the `value` are the Rust types.
    fn rewritten_map_setter<F>(
        &self,
        field: &F,
        rewrite: &Rewrite<'_>,
        tag: &TypeTag,
        key: &str,
        value: &str,
    ) -> Function
    where
        F: TypedField,
    {
        let (param, argument): (String, &str) = self.element_param(tag, value);
        let (io, bytes, noun): (&str, &str, &str) = (Self::SUPPORT, rewrite.bytes, rewrite.noun);
        Function::from(
            Signature::from(self.element_setter_ident(field))
                .with_receiver(Receiver::BorrowedMut)
                .with_param(Var::from(("key", format!("&{key}"))))
                .with_param(Var::from(("value", param)))
                .with_result(format!("Result<(), {}>", Self::ERROR)),
        )
        .with_comment(format!(" Sets the value of the `key` of the `{}` field.", field.name()))
        .with_comment("")
        .with_comment(" # Errors")
        .with_comment(" Returns an error if the key or the value can't be encoded or has too many levels.")
        .with_comment(format!(" Returns an error if the {noun} would be too large."))
        .with_access(Access::Public)
        .with_semi(format!(
            "let encoded: Vec<u8> = unsafe {{ {io}::map_with_entry_unchecked::<{key}, {value}, _>({bytes}, key, {argument}) }}?"
        ))
        .with_literal(rewrite.set)
    }

    /// Generates the remover of an entry of the map `field`.
    ///
    /// # Note
    /// - The `key` & the `value` are the Rust types of the map.
    fn rewritten_map_remover<F>(
        &self,
        field: &F,
        rewrite: &Rewrite<'_>,
        key: &str,
        value: &str,
    ) -> Function
    where
        F: TypedField,
    {
        let (io, bytes, noun, set): (&str, &str, &str, &str) =
            (Self::SUPPORT, rewrite.bytes, rewrite.noun, rewrite.set);
        Function::from(
            Signature::from(self.entry_remover_ident(field))
                .with_receiver(Receiver::BorrowedMut)
                .with_param(Var::from(("key", format!("&{key}"))))
                .with_result(format!("Result<bool, {}>", Self::ERROR)),
        )
        .with_comment(format!(
            " Removes the entry of the `key` from the `{}` field. Returns if the key was in the map.",
            field.name()
        ))
        .with_comment("")
        .with_comment(" # Errors")
        .with_comment(format!(" Returns an error if the {noun} can't be encoded again."))
        .with_access(Access::Public)
        .with_literal(format!(
            "match unsafe {{ {io}::map_without_entry_unchecked::<{key}, {value}>({bytes}, key) }}? {{ Some(encoded) => {{ {set}?; Ok(true) }} None => Ok(false), }}"
        ))
    }

    /// Generates the adder of an element of the set `field`.
    ///
    /// # Note
    /// - The elements have the `base` Rust type.
    fn rewritten_set_adder<F>(&self, field: &F, rewrite: &Rewrite<'_>, base: &str) -> Function
    where
        F: TypedField,
    {
        let ident: String = self.element_setter_ident(field);
        self.rewritten_set_editor(rewrite, ident, "set_with_element_unchecked", base)
            .with_comment(format!(
                " Adds the `value` to the `{}` field. Returns if it wasn't in the set.",
                field.name()
            ))
            .with_comment("")
            .with_comment(" # Errors")
            .with_comment(" Returns an error if the value can't be encoded or has too many levels.")
            .with_comment(format!(
                " Returns an error if the {} would be too large.",
                rewrite.noun
            ))
    }

    /// Generates the remover of an element of the set `field`.
    ///
    /// # Note
    /// - The elements have the `base` Rust type.
    fn rewritten_set_remover<F>(&self, field: &F, rewrite: &Rewrite<'_>, base: &str) -> Function
    where
        F: TypedField,
    {
        let ident: String = self.element_remover_ident(field);
        self.rewritten_set_editor(rewrite, ident, "set_without_element_unchecked", base)
            .with_comment(format!(
                " Removes the `value` from the `{}` field. Returns if it was in the set.",
                field.name()
            ))
            .with_comment("")
            .with_comment(" # Errors")
            .with_comment(format!(
                " Returns an error if the {} can't be encoded again.",
                rewrite.noun
            ))
    }

    /// Generates the set editor `ident`, which calls the runtime `function`, without its comments.
    ///
    /// # Note
    /// - The elements have the `base` Rust type.
    /// - The set is only written again when it changes.
    fn rewritten_set_editor(
        &self,
        rewrite: &Rewrite<'_>,
        ident: String,
        function: &str,
        base: &str,
    ) -> Function {
        let (io, bytes, set): (&str, &str, &str) = (Self::SUPPORT, rewrite.bytes, rewrite.set);
        Function::from(
            Signature::from(ident)
                .with_receiver(Receiver::BorrowedMut)
                .with_param(Var::from(("value", format!("&{base}"))))
                .with_result(format!("Result<bool, {}>", Self::ERROR)),
        )
        .with_access(Access::Public)
        .with_literal(format!(
            "match unsafe {{ {io}::{function}::<{base}>({bytes}, value) }}? {{ Some(encoded) => {{ {set}?; Ok(true) }} None => Ok(false), }}"
        ))
    }

    /// Gets the parameter type & the source expression of an element of the `type_tag`.
    ///
    /// # Note
    /// - The source expression borrows the parameter `value`.
    /// - Text is a `&str`, & any other element is a borrow of the `rust` type.
    fn element_param(&self, type_tag: &TypeTag, rust: &str) -> (String, &'static str) {
        match type_tag {
            TypeTag::General(GeneralType::String) => ("&str".to_string(), "&value"),
            _ => (format!("&{rust}"), "value"),
        }
    }
}
