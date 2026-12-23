use crate::rust::{FieldKind, Form, RustGenerator, TypedField};
use code_gen::WithStatements;
use code_gen::rust::{
    Access, Function, RustType, Signature, Var, WithAccess, WithAttributes, WithComments,
    WithResult, WithUnsafeFlag, WithVarParams,
};
use proto_packet_tree::{GeneralType, TypeTag};

impl RustGenerator {
    //! Form Construction

    /// Generates the start of the validating constructor of an encoded form of a `noun`.
    ///
    /// # Note
    /// - The constructor takes bytes of the `bytes_type`.
    pub(crate) fn gen_form_new(&self, noun: &str, bytes_type: &str) -> Function {
        let signature: Signature = Signature::from(Self::CONSTRUCTOR)
            .with_param(Var::from(("bytes", bytes_type)))
            .with_result(format!("Result<Self, {}>", Self::ERROR));
        Function::from(signature)
            .with_comment(format!(" Creates a new {noun} with the `bytes`."))
            .with_comment("")
            .with_comment(" # Errors")
            .with_comment(" Returns an error if the `bytes` are not a valid encoding.")
            .with_access(Access::Public)
    }

    /// Generates the constructor of an encoded form of a `noun` that skips validation.
    ///
    /// # Note
    /// - The constructor takes bytes of the `bytes_type`.
    pub(crate) fn gen_form_new_unchecked(&self, noun: &str, bytes_type: &str) -> Function {
        let signature: Signature = Signature::from("new_unchecked")
            .with_unsafe(true)
            .with_param(Var::from(("bytes", bytes_type)))
            .with_result("Self");
        Function::from(signature)
            .with_comment(format!(
                " Creates a new {noun} with the `bytes`, without validating them."
            ))
            .with_comment("")
            .with_comment(" # Safety")
            .with_comment(" The `bytes` must be a valid encoding.")
            .with_attribute("inline")
            .with_access(Access::Public)
            .with_const(true)
            .with_literal("Self { bytes }")
    }
}

impl RustGenerator {
    //! Getters

    /// Generates the start of the getter of the `field` in the `form`, with the `signature`.
    ///
    /// # Note
    /// - A getter is `#[must_use]`, unless the type it returns already is.
    /// - The getter of a deprecated field is deprecated.
    pub(crate) fn gen_field_getter<F>(
        &self,
        field: &F,
        form: Form,
        signature: Signature,
    ) -> Function
    where
        F: TypedField,
    {
        let mut getter: Function = Function::from(signature).with_comment(format!(
            " Gets the `{}` {}.",
            field.name(),
            field.noun()
        ));
        if !self.is_getter_type_must_use(field, form) {
            getter.add_attribute("must_use");
        }
        self.add_deprecated(&mut getter, field.is_deprecated());
        getter.with_access(Access::Public)
    }

    /// Checks if the type the getter of the `field` returns in the `form` is `#[must_use]`.
    ///
    /// # Note
    /// - A float, a time type or an enum is returned whole from every form.
    /// - A bitset getter returns a `Bitset` or a `BitsetRef`, and both are `#[must_use]`.
    /// - So does a `bigint` getter, with a `BigInt` or a `BigIntRef`.
    /// - A struct, a slice or an array is borrowed from a native type.
    /// - Every form of a struct, a message or a variant is `#[must_use]`.
    /// - A ref or a view of a list, an array or a map of the runtime is `#[must_use]`.
    /// - An `Option` isn't `#[must_use]`.
    fn is_getter_type_must_use<F>(&self, field: &F, form: Form) -> bool
    where
        F: TypedField,
    {
        if field.is_optional() {
            return false;
        }
        if *field.kind() == FieldKind::Enum {
            return true;
        }
        match field.type_tag() {
            type_tag @ (TypeTag::General(_)
            | TypeTag::Integer(_)
            | TypeTag::Float(_)
            | TypeTag::Fixed(_)
            | TypeTag::Probability(_)
            | TypeTag::Time(_)) => self.is_type_must_use(type_tag),
            TypeTag::List { base } => form != Form::Native || self.is_type_must_use(base),
            TypeTag::Named(_) => true,
            type_tag @ TypeTag::Array { .. } => {
                form != Form::Native || self.is_type_must_use(type_tag)
            }
            TypeTag::Set { .. } | TypeTag::Map { .. } => form != Form::Native,
            TypeTag::Option { .. } => false,
        }
    }

    /// Checks if the native Rust type of the `type_tag` is `#[must_use]`.
    ///
    /// # Note
    /// - A struct, a float, a `fixed`, a probability, a time type, a bitset and a `bigint` are.
    /// - An array is when its base type is.
    fn is_type_must_use(&self, type_tag: &TypeTag) -> bool {
        match type_tag {
            TypeTag::Named(_)
            | TypeTag::Float(_)
            | TypeTag::Fixed(_)
            | TypeTag::Probability(_)
            | TypeTag::Time(_)
            | TypeTag::General(GeneralType::Bitset | GeneralType::BigInt) => true,
            TypeTag::Array { base, .. } => self.is_type_must_use(base),
            TypeTag::General(_)
            | TypeTag::Integer(_)
            | TypeTag::List { .. }
            | TypeTag::Set { .. }
            | TypeTag::Map { .. }
            | TypeTag::Option { .. } => false,
        }
    }

    /// Gets the Rust type the getter of the `field` returns in the `form`.
    ///
    /// # Note
    /// - A value is returned whole, and a string is borrowed for the `lifetime`.
    /// - An empty `lifetime` is elided.
    /// - A struct, a message, an array, a set or a map is borrowed from a native type.
    /// - A list is a slice from a native type.
    /// - An encoded form returns the ref of a struct, a message or a collection.
    /// - A view returns the view of a struct, a message or a collection.
    /// - An optional value is borrowed from a native type.
    /// - An optional value is the ref or the view of its `Element` impl in the other forms.
    pub(crate) fn field_getter_type<F>(&self, field: &F, form: Form, lifetime: &str) -> RustType
    where
        F: TypedField,
    {
        let getter: RustType = self.field_value_getter_type(field, form, lifetime);
        if field.is_optional() {
            getter.to_option()
        } else {
            getter
        }
    }

    /// Gets the type a getter of the `field` gives in the `form` when the field is present.
    ///
    /// # Note
    /// - The `lifetime` is of the borrowed data.
    /// - The type is the one of [RustGenerator::field_getter_type], without the `Option`.
    pub(crate) fn field_value_getter_type<F>(
        &self,
        field: &F,
        form: Form,
        lifetime: &str,
    ) -> RustType
    where
        F: TypedField,
    {
        let reference: String = if lifetime.is_empty() {
            "&".to_string()
        } else {
            format!("&{lifetime} ")
        };
        let life: &str = if lifetime.is_empty() { "'_" } else { lifetime };
        let Some([native, encoded, view]) = self.getter_form_types(field.kind(), life) else {
            return match field.kind() {
                FieldKind::String => RustType::from(format!("{reference}str")),
                _ => RustType::from(field.value_type()),
            };
        };
        RustType::from(match form {
            Form::Native | Form::Builder => format!("{reference}{native}"),
            Form::Ref | Form::Mut | Form::Buf => encoded,
            Form::View | Form::ViewMut => view,
        })
    }

    /// Checks if a getter of the `field` gives a borrow or a ref, and not the value itself.
    pub(crate) fn is_getter_borrowed<F>(&self, field: &F) -> bool
    where
        F: TypedField,
    {
        self.getter_form_types(field.kind(), "'_").is_some()
    }

    /// Gets the types a getter of a field of the `kind` gives in a native, encoded and view form.
    ///
    /// # Note
    /// - The native type is borrowed, and the encoded and the view types have the `life` lifetime.
    /// - A value, an enum and a string have no such types.
    fn getter_form_types(&self, kind: &FieldKind, life: &str) -> Option<[String; 3]> {
        let io: &str = Self::IO;
        Some(match kind {
            FieldKind::Set { set, base } => [
                set.clone(),
                format!("{io}::SetRef<{life}, {base}>"),
                format!("{io}::SetView<{life}, {base}>"),
            ],
            FieldKind::Map { map, key, value } => [
                map.clone(),
                format!("{io}::MapRef<{life}, {key}, {value}>"),
                format!("{io}::MapView<{life}, {key}, {value}>"),
            ],
            FieldKind::Array { array, base, len } => [
                array.clone(),
                format!("{io}::ArrayRef<{life}, {base}, {len}>"),
                format!("{io}::ArrayView<{life}, {base}, {len}>"),
            ],
            FieldKind::List { base } => [
                format!("[{base}]"),
                format!("{io}::ListRef<{life}, {base}>"),
                format!("{io}::ListView<{life}, {base}>"),
            ],
            FieldKind::Element { element } => [
                element.clone(),
                format!("<{element} as {io}::Element>::Ref<{life}>"),
                format!("<{element} as {io}::Element>::View<{life}>"),
            ],
            FieldKind::TypeDec {
                path,
                ref_path,
                view_path,
                ..
            } => [
                path.clone(),
                format!("{ref_path}<{life}>"),
                format!("{view_path}<{life}>"),
            ],
            FieldKind::Value | FieldKind::Enum | FieldKind::String => return None,
        })
    }

    /// Gets the expression the getter of a native type returns for the `field`.
    ///
    /// # Note
    /// - The `value` is the field of the type.
    /// - A boxed field is borrowed as its value, so the `Box` is hidden.
    pub(crate) fn field_borrowed_expression<F>(&self, field: &F, value: &str) -> String
    where
        F: TypedField,
    {
        if self.is_deref_getter(field) {
            return format!("{value}.as_deref()");
        }
        match field.kind() {
            FieldKind::Value | FieldKind::Enum => value.to_string(),
            _ if field.is_optional() => format!("{value}.as_ref()"),
            FieldKind::String => format!("{value}.as_str()"),
            FieldKind::List { .. } => format!("{value}.as_slice()"),
            FieldKind::TypeDec { .. }
            | FieldKind::Array { .. }
            | FieldKind::Set { .. }
            | FieldKind::Map { .. }
            | FieldKind::Element { .. } => format!("&{value}"),
        }
    }

    /// Checks if the getter of the native type borrows the `field` with `as_deref`.
    ///
    /// # Note
    /// - An optional string, list or boxed field is borrowed as its target type.
    /// - A getter that calls `as_deref` can't be `const`.
    pub(crate) fn is_deref_getter<F>(&self, field: &F) -> bool
    where
        F: TypedField,
    {
        let is_deref_kind: bool =
            matches!(field.kind(), FieldKind::String | FieldKind::List { .. });
        field.is_optional() && (field.is_boxed() || is_deref_kind)
    }

    /// Gets the functions that make a view of a value of the `kind`, from a native or encoded one.
    pub(crate) fn view_froms(&self, kind: &FieldKind) -> Option<(String, String)> {
        self.view_from(kind, true).zip(self.view_from(kind, false))
    }

    /// Gets the path of the function that converts a field of the `kind` to its view.
    ///
    /// # Note
    /// - The function converts from a native type if `is_native` and from an encoded form if not.
    /// - A struct, a list, an array, a set, a map and an optional value have a view.
    /// - A field with a view is a native value in one form and a ref in the other.
    /// - A value and a string are the same in both forms.
    /// - An optional value has its view from its `Element` impl, with a function for each form.
    pub(crate) fn view_from(&self, kind: &FieldKind, is_native: bool) -> Option<String> {
        match kind {
            FieldKind::TypeDec { view_from, .. } => Some(view_from.clone()),
            FieldKind::Set { .. } => Some(format!("{}::SetView::from", Self::IO)),
            FieldKind::Map { .. } => Some(format!("{}::MapView::from", Self::IO)),
            FieldKind::Array { .. } => Some(format!("{}::ArrayView::from", Self::IO)),
            FieldKind::List { .. } => Some(format!("{}::ListView::from", Self::IO)),
            FieldKind::Element { element } => Some(format!(
                "<{element} as {}::Element>::{}",
                Self::IO,
                if is_native {
                    "element_view"
                } else {
                    "ref_view"
                }
            )),
            FieldKind::Value | FieldKind::String | FieldKind::Enum => None,
        }
    }
}
