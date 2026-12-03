use crate::rust::{FieldKind, Rewrite, RustGenerator, TypedField};
use code_gen::WithStatements;
use code_gen::rust::{
    Access, Function, Receiver, Signature, Var, WithAccess, WithComments, WithReceiver, WithResult,
    WithVarParams,
};
use proto_packet_tree::{GeneralType, TypeTag};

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
        let mut setter: Function = Function::from(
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
        .with_literal("Some(std::mem::replace(element, value))");
        if field.is_optional() {
            setter.add_comment(" An absent field returns `None` too.");
        }
        setter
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
                .with_param(Var::from(("key", self.key_param(field, key))))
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
                .with_param(Var::from(("value", self.key_param(field, base))))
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

    /// Gets the expression that gets the encoding of the optional `field` of a buf.
    ///
    /// # Note
    /// - An absent list or map is encoded as empty.
    /// - An absent array has no encoding, so setting one of its elements fails.
    pub(crate) fn optional_field_bytes<F>(&self, field: &F) -> String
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

    /// Generates the setters of the elements of the list, the array, the set or the map `field`.
    ///
    /// # Note
    /// - The setters write the whole field again, as the `rewrite` says.
    pub(crate) fn rewritten_element_setters<F>(
        &self,
        field: &F,
        rewrite: &Rewrite<'_>,
    ) -> Vec<Function>
    where
        F: TypedField,
    {
        let setters: Vec<Function> = match (field.type_tag(), field.kind()) {
            (TypeTag::List { base: tag }, FieldKind::List { base }) => {
                let function: String = format!("list_with_element_unchecked::<{base}, _>");
                vec![self.rewritten_list_setter(field, rewrite, tag, base, function)]
            }
            (TypeTag::Array { base: tag, .. }, FieldKind::Array { base, len, .. }) => {
                let function: String = format!("array_with_element_unchecked::<{base}, {len}, _>");
                vec![self.rewritten_list_setter(field, rewrite, tag, base, function)]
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
    /// - The runtime `function` gets the encoding with the element.
    fn rewritten_list_setter<F>(
        &self,
        field: &F,
        rewrite: &Rewrite<'_>,
        tag: &TypeTag,
        base: &str,
        function: String,
    ) -> Function
    where
        F: TypedField,
    {
        let (param, value): (String, &str) = self.element_param(tag, base);
        let call: String = format!("{function}({}, index, {value})", rewrite.bytes());
        let mut errors: Vec<String> =
            vec![" Returns an error if the `index` is past the last element.".to_string()];
        if field.is_optional() && matches!(field.kind(), FieldKind::Array { .. }) {
            errors.push(" Returns an error if the field is absent.".to_string());
        }
        errors.push(
            " Returns an error if the element can't be encoded or has too many levels.".to_string(),
        );
        errors.push(format!(
            " Returns an error if the {} would be too large.",
            rewrite.noun()
        ));
        self.rewritten_setter_start(
            Signature::from(self.element_setter_ident(field))
                .with_param(Var::from(("index", "usize")))
                .with_param(Var::from(("value", param))),
            format!(
                " Sets the element at the `index` of the `{}` field.",
                field.name()
            ),
            errors,
        )
        .with_literal(self.rewrite_with(rewrite, call.as_str()))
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
        let call: String = format!(
            "map_with_entry_unchecked::<{key}, {value}, _, _>({}, key, {argument})",
            rewrite.bytes()
        );
        let errors: Vec<String> = vec![
            " Returns an error if the key or the value can't be encoded or has too many levels."
                .to_string(),
            format!(
                " Returns an error if the {} would be too large.",
                rewrite.noun()
            ),
        ];
        self.rewritten_setter_start(
            Signature::from(self.element_setter_ident(field))
                .with_param(Var::from(("key", self.key_param(field, key))))
                .with_param(Var::from(("value", param))),
            format!(
                " Sets the value of the `key` of the `{}` field.",
                field.name()
            ),
            errors,
        )
        .with_literal(self.rewrite_with(rewrite, call.as_str()))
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
        let call: String = format!(
            "map_without_entry_unchecked::<{key}, {value}, _>({}, key)",
            rewrite.bytes()
        );
        let errors: Vec<String> = vec![format!(
            " Returns an error if the {} can't be encoded again.",
            rewrite.noun()
        )];
        self.rewritten_editor_start(
            Signature::from(self.entry_remover_ident(field))
                .with_param(Var::from(("key", self.key_param(field, key)))),
            format!(
                " Removes the `key` from the `{}` field. Returns if it was in the map.",
                field.name()
            ),
            errors,
        )
        .with_literal(self.rewrite_if_changed(rewrite, call.as_str()))
    }

    /// Generates the adder of an element of the set `field`.
    ///
    /// # Note
    /// - The elements have the `base` Rust type.
    fn rewritten_set_adder<F>(&self, field: &F, rewrite: &Rewrite<'_>, base: &str) -> Function
    where
        F: TypedField,
    {
        let call: String = format!(
            "set_with_element_unchecked::<{base}, _>({}, value)",
            rewrite.bytes()
        );
        let errors: Vec<String> = vec![
            " Returns an error if the value can't be encoded or has too many levels.".to_string(),
            format!(
                " Returns an error if the {} would be too large.",
                rewrite.noun()
            ),
        ];
        self.rewritten_editor_start(
            Signature::from(self.element_setter_ident(field))
                .with_param(Var::from(("value", self.key_param(field, base)))),
            format!(
                " Adds the `value` to the `{}` field. Returns if it wasn't in the set.",
                field.name()
            ),
            errors,
        )
        .with_literal(self.rewrite_if_changed(rewrite, call.as_str()))
    }

    /// Generates the remover of an element of the set `field`.
    ///
    /// # Note
    /// - The elements have the `base` Rust type.
    fn rewritten_set_remover<F>(&self, field: &F, rewrite: &Rewrite<'_>, base: &str) -> Function
    where
        F: TypedField,
    {
        let call: String = format!(
            "set_without_element_unchecked::<{base}, _>({}, value)",
            rewrite.bytes()
        );
        let errors: Vec<String> = vec![format!(
            " Returns an error if the {} can't be encoded again.",
            rewrite.noun()
        )];
        self.rewritten_editor_start(
            Signature::from(self.element_remover_ident(field))
                .with_param(Var::from(("value", self.key_param(field, base)))),
            format!(
                " Removes the `value` from the `{}` field. Returns if it was in the set.",
                field.name()
            ),
            errors,
        )
        .with_literal(self.rewrite_if_changed(rewrite, call.as_str()))
    }

    /// Generates the start of a rewritten setter with the `signature`, the `doc` & the `errors`.
    ///
    /// # Note
    /// - The setter returns nothing, or an error.
    fn rewritten_setter_start(
        &self,
        signature: Signature,
        doc: String,
        errors: Vec<String>,
    ) -> Function {
        let signature: Signature = signature.with_result(format!("Result<(), {}>", Self::ERROR));
        self.rewritten_start(signature, doc, errors)
    }

    /// Generates the start of a rewritten editor with the `signature`, the `doc` & the `errors`.
    ///
    /// # Note
    /// - The editor returns if it changed the field, or an error.
    fn rewritten_editor_start(
        &self,
        signature: Signature,
        doc: String,
        errors: Vec<String>,
    ) -> Function {
        let signature: Signature = signature.with_result(format!("Result<bool, {}>", Self::ERROR));
        self.rewritten_start(signature, doc, errors)
    }

    /// Generates the start of a rewritten function with the `signature`, the `doc` & the `errors`.
    fn rewritten_start(&self, signature: Signature, doc: String, errors: Vec<String>) -> Function {
        let mut function: Function = Function::from(signature.with_receiver(Receiver::BorrowedMut))
            .with_comment(doc)
            .with_comment("")
            .with_comment(" # Errors");
        for error in errors {
            function.add_comment(error);
        }
        function.with_access(Access::Public)
    }

    /// Gets the unsafe block that writes the field again with the encoding the runtime `call` gets.
    fn rewrite_with(&self, rewrite: &Rewrite<'_>, call: &str) -> String {
        format!(
            "unsafe {{ let encoded: Vec<u8> = {}::{call}?; {} }}",
            Self::SUPPORT,
            rewrite.set()
        )
    }

    /// Gets the unsafe block that writes the field again if the runtime `call` changes it.
    ///
    /// # Note
    /// - The `call` gets the encoding of the changed field, or `None` when it doesn't change.
    /// - The block gives if the field changed.
    fn rewrite_if_changed(&self, rewrite: &Rewrite<'_>, call: &str) -> String {
        format!(
            "unsafe {{ match {}::{call}? {{ Some(encoded) => {{ {}?; Ok(true) }} None => Ok(false), }} }}",
            Self::SUPPORT,
            rewrite.set()
        )
    }

    /// Gets the parameter type of a key of the map `field` or an element of the set `field`.
    ///
    /// # Note
    /// - A key or an element of the `rust` type is borrowed, & text is a `&str`.
    fn key_param<F>(&self, field: &F, rust: &str) -> String
    where
        F: TypedField,
    {
        match field.type_tag() {
            TypeTag::Map { key: type_tag, .. } | TypeTag::Set { base: type_tag } => {
                self.element_param(type_tag, rust).0
            }
            _ => format!("&{rust}"),
        }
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
