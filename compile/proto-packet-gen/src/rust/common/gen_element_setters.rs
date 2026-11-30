use crate::FieldLayout;
use crate::rust::{
    FieldKind, MessageContext, RustGenerator, StructContext, StructFieldContext, TypeDecContext,
    TypedField,
};
use code_gen::WithStatements;
use code_gen::rust::{
    Access, Function, Receiver, Signature, Var, WithAccess, WithComments, WithReceiver, WithResult,
    WithVarParams,
};
use proto_packet_tree::{GeneralType, TypeTag};

/// How an element setter writes its whole field again.
struct Rewrite<'a> {
    /// The word for the type of the field in a comment. (ex: `struct`)
    noun: &'a str,

    /// The expression that gets the encoding of the field.
    bytes: &'a str,

    /// The expression that sets the field to the `encoded` bytes.
    set: &'a str,
}

impl RustGenerator {
    //! Element Setters

    /// Generates the setters of the elements of the list, array or map `field` of a native type.
    ///
    /// # Note
    /// - The setters set the elements in place.
    /// - An optional field has no element setters.
    pub(crate) fn gen_native_element_setters<F>(&self, field: &F) -> Vec<Function>
    where
        F: TypedField,
    {
        if field.is_optional() {
            return Vec::default();
        }
        let idents: Vec<String> = self.element_setter_idents(field.rust_name(), field.type_tag());
        let ident: &str = field.ident();
        let setters: Vec<Function> = match field.kind() {
            FieldKind::List { base } | FieldKind::Array { base, .. } => vec![
                Function::from(
                    Signature::from(idents[0].as_str())
                        .with_receiver(Receiver::BorrowedMut)
                        .with_param(Var::from(("index", "usize")))
                        .with_param(Var::from(("value", base.as_str())))
                        .with_result(format!("Option<{base}>")),
                )
                .with_comment(format!(
                    " Sets the element at the `index` of the `{}` field. Returns the previous element, or",
                    field.name()
                ))
                .with_comment(" `None` if the `index` is past the last element, which leaves the field as it is.")
                .with_access(Access::Public)
                .with_literal(format!(
                    "self.{ident}.get_mut(index).map(|element: &mut {base}| std::mem::replace(element, value))"
                )),
            ],
            FieldKind::Map { key, value, .. } => vec![
                Function::from(
                    Signature::from(idents[0].as_str())
                        .with_receiver(Receiver::BorrowedMut)
                        .with_param(Var::from(("key", key.as_str())))
                        .with_param(Var::from(("value", value.as_str())))
                        .with_result(format!("Option<{value}>")),
                )
                .with_comment(format!(
                    " Sets the value of the `key` of the `{}` field. Returns the previous value.",
                    field.name()
                ))
                .with_access(Access::Public)
                .with_literal(format!("self.{ident}.insert(key, value)")),
                Function::from(
                    Signature::from(idents[1].as_str())
                        .with_receiver(Receiver::BorrowedMut)
                        .with_param(Var::from(("key", format!("&{key}"))))
                        .with_result(format!("Option<{value}>")),
                )
                .with_comment(format!(
                    " Removes the entry of the `key` from the `{}` field. Returns its value.",
                    field.name()
                ))
                .with_access(Access::Public)
                .with_literal(format!("self.{ident}.remove(key)")),
            ],
            _ => Vec::default(),
        };
        setters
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
            .map(|(field, base, len, offset): (&StructFieldContext, &str, u32, usize)| {
                self.array_element_setter(field, base)
                    .with_comment(" The element is set in place.")
                    .with_literal(format!(
                        "unsafe {{ {}::set_array_element_unchecked::<{base}, {len}>(self.bytes, {offset}, index, value) }}",
                        Self::IO
                    ))
            })
            .collect()
    }

    /// Generates the setters of the elements of the fixed-size arrays of a struct view mut.
    pub(crate) fn gen_view_mut_element_setters(&self, context: &StructContext) -> Vec<Function> {
        self.header_arrays(context)
            .into_iter()
            .map(|(field, base, _, _): (&StructFieldContext, &str, u32, usize)| {
                let setter: String = self.element_setter_idents(field.rust_name(), field.type_tag())
                    [0]
                .clone();
                self.array_element_setter(field, base).with_literal(format!(
                    "match self {{ Self::{}(native) => native.{setter}(index, value).map(|_| ()).ok_or({}::IndexOutOfRange), Self::{}(encoded) => encoded.{setter}(index, value), }}",
                    Self::VIEW_NATIVE,
                    Self::DECODE_ERROR,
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
    /// - An optional field has no element setters.
    pub(crate) fn gen_buf_element_setters(&self, context: &StructContext) -> Vec<Function> {
        let mut setters: Vec<Function> = self
            .header_arrays(context)
            .into_iter()
            .map(
                |(field, base, _, _): (&StructFieldContext, &str, u32, usize)| {
                    let setter: String =
                        self.element_setter_idents(field.rust_name(), field.type_tag())[0].clone();
                    self.array_element_setter(field, base)
                        .with_comment(" The element is set in place.")
                        .with_literal(format!("self.as_mut().{setter}(index, value)"))
                },
            )
            .collect();
        for field in context.tail_fields() {
            let FieldLayout::Tail { ends, count, index } = field.layout() else {
                continue;
            };
            if field.is_optional() {
                continue;
            }
            let bytes: String = format!("self.as_ref().{}().as_bytes()", self.getter_ident(field));
            let set: String = format!(
                "unsafe {{ {}::set_tail_unchecked(&mut self.bytes, {ends}, {count}, {index}, &encoded) }}",
                Self::IO
            );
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
            let bytes: String = format!(
                "self.as_ref().{}().map(|value| value.as_bytes()).unwrap_or_default()",
                self.getter_ident(field)
            );
            let set: String = format!(
                "unsafe {{ {}::set_field_value_unchecked(&mut self.bytes, {}, Some(&encoded)) }}",
                Self::MESSAGE,
                field.tag_number()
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

    /// Gets the non-optional fixed-size arrays of the header of the struct.
    ///
    /// # Note
    /// - Each array comes with the Rust type of an element, its length & its offset.
    fn header_arrays<'a>(
        &self,
        context: &'a StructContext,
    ) -> Vec<(&'a StructFieldContext, &'a str, u32, usize)> {
        context
            .header_fields()
            .into_iter()
            .filter(|field: &&StructFieldContext| !field.is_optional())
            .filter_map(
                |field: &StructFieldContext| match (field.layout(), field.kind()) {
                    (FieldLayout::Bytes { offset, .. }, FieldKind::Array { base, len, .. }) => {
                        Some((field, base.as_str(), *len, offset))
                    }
                    _ => None,
                },
            )
            .collect()
    }

    /// Creates the setter of an element of the array `field`.
    ///
    /// # Note
    /// - The setter takes the element by value, as the `base` Rust type.
    fn array_element_setter(&self, field: &StructFieldContext, base: &str) -> Function {
        let ident: String =
            self.element_setter_idents(field.rust_name(), field.type_tag())[0].clone();
        Function::from(
            Signature::from(ident)
                .with_receiver(Receiver::BorrowedMut)
                .with_param(Var::from(("index", "usize")))
                .with_param(Var::from(("value", base)))
                .with_result(format!("Result<(), {}>", Self::DECODE_ERROR)),
        )
        .with_comment(format!(
            " Sets the element at the `index` of the `{}` field.",
            field.name()
        ))
        .with_comment("")
        .with_comment(" # Errors")
        .with_comment(" Returns an error if the `index` is past the last element.")
        .with_access(Access::Public)
    }

    /// Generates the setters of the elements of the list, the array or the map `field`.
    ///
    /// # Note
    /// - The setters write the whole field again, as the `rewrite` says.
    fn rewritten_element_setters<F>(&self, field: &F, rewrite: &Rewrite<'_>) -> Vec<Function>
    where
        F: TypedField,
    {
        match (field.type_tag(), field.kind()) {
            (TypeTag::List { base: tag }, FieldKind::List { base })
            | (TypeTag::Array { base: tag, .. }, FieldKind::Array { base, .. }) => {
                vec![self.rewritten_list_setter(field, rewrite, tag, base)]
            }
            (TypeTag::Map { value: tag, .. }, FieldKind::Map { key, value, .. }) => vec![
                self.rewritten_map_setter(field, rewrite, tag, key, value),
                self.rewritten_map_remover(field, rewrite, key, value),
            ],
            _ => Vec::default(),
        }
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
        let ident: String =
            self.element_setter_idents(field.rust_name(), field.type_tag())[0].clone();
        let (param, value): (String, &str) = self.element_param(tag, base);
        let function: String = match field.type_tag() {
            TypeTag::Array { len, .. } => {
                format!("array_with_element_unchecked::<{base}, {len}, _>")
            }
            _ => format!("list_with_element_unchecked::<{base}, _>"),
        };
        let (io, bytes, noun): (&str, &str, &str) = (Self::IO, rewrite.bytes, rewrite.noun);
        Function::from(
            Signature::from(ident)
                .with_receiver(Receiver::BorrowedMut)
                .with_param(Var::from(("index", "usize")))
                .with_param(Var::from(("value", param)))
                .with_result(format!("Result<(), {}>", Self::DECODE_ERROR)),
        )
        .with_comment(format!(" Sets the element at the `index` of the `{}` field.", field.name()))
        .with_comment("")
        .with_comment(" # Errors")
        .with_comment(" Returns an error if the `index` is past the last element.")
        .with_comment(format!(
            " Returns an error if the element can't be encoded or has too many levels, or if the {noun} would be too large."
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
        let ident: String =
            self.element_setter_idents(field.rust_name(), field.type_tag())[0].clone();
        let (param, argument): (String, &str) = self.element_param(tag, value);
        let (io, bytes, noun): (&str, &str, &str) = (Self::IO, rewrite.bytes, rewrite.noun);
        Function::from(
            Signature::from(ident)
                .with_receiver(Receiver::BorrowedMut)
                .with_param(Var::from(("key", format!("&{key}"))))
                .with_param(Var::from(("value", param)))
                .with_result(format!("Result<(), {}>", Self::DECODE_ERROR)),
        )
        .with_comment(format!(" Sets the value of the `key` of the `{}` field.", field.name()))
        .with_comment("")
        .with_comment(" # Errors")
        .with_comment(" Returns an error if the key or the value can't be encoded or has too many levels,")
        .with_comment(format!(" or if the {noun} would be too large."))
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
        let ident: String =
            self.element_setter_idents(field.rust_name(), field.type_tag())[1].clone();
        let (io, bytes, noun, set): (&str, &str, &str, &str) =
            (Self::IO, rewrite.bytes, rewrite.noun, rewrite.set);
        Function::from(
            Signature::from(ident)
                .with_receiver(Receiver::BorrowedMut)
                .with_param(Var::from(("key", format!("&{key}"))))
                .with_result(format!("Result<bool, {}>", Self::DECODE_ERROR)),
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
