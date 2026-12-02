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
    /// - A bitset getter returns a `Bitset` or an `BitsetRef`, & both are `#[must_use]`.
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
    /// - A struct, a float, a time type & a bitset are. An array is when its base type is.
    fn is_type_must_use(&self, type_tag: &TypeTag) -> bool {
        match type_tag {
            TypeTag::Named(_)
            | TypeTag::Float(_)
            | TypeTag::Time(_)
            | TypeTag::General(GeneralType::Bitset) => true,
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
    /// - A value is returned whole, & a string is borrowed for the `lifetime`. (an empty one is elided)
    /// - A struct, a message, an array or a map is borrowed from a native type.
    /// - A list is a slice from a native type.
    /// - An encoded form returns the ref of a struct, a message, a list, an array or a map.
    /// - A view returns the view of a struct, a message, a list, an array or a map.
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
                _ => self.rust_type(field.type_tag()),
            };
        };
        RustType::from(match form {
            Form::Native | Form::Builder => format!("{reference}{native}"),
            Form::Ref | Form::Mut | Form::Buf => encoded,
            Form::View | Form::ViewMut => view,
        })
    }

    /// Gets the types a getter of a field of the `kind` gives in a native, an encoded & a view form.
    ///
    /// # Note
    /// - The native type is borrowed, & the encoded & the view types have the `life` lifetime.
    /// - A value, an enum & a string have no such types.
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
        if field.is_boxed() && field.is_optional() {
            return format!("{value}.as_deref()");
        }
        match (field.kind(), field.is_optional()) {
            (FieldKind::Value | FieldKind::Enum, _) => value.to_string(),
            (FieldKind::String, false) => format!("{value}.as_str()"),
            (FieldKind::String, true) => format!("{value}.as_deref()"),
            (
                FieldKind::TypeDec { .. }
                | FieldKind::Array { .. }
                | FieldKind::Set { .. }
                | FieldKind::Map { .. }
                | FieldKind::Element { .. },
                false,
            ) => format!("&{value}"),
            (
                FieldKind::TypeDec { .. }
                | FieldKind::Array { .. }
                | FieldKind::Set { .. }
                | FieldKind::Map { .. }
                | FieldKind::Element { .. },
                true,
            ) => format!("{value}.as_ref()"),
            (FieldKind::List { .. }, false) => format!("{value}.as_slice()"),
            (FieldKind::List { .. }, true) => format!("{value}.as_deref()"),
        }
    }

    /// Gets the functions that make a view of a value of the `kind`, from a native & an encoded one.
    pub(crate) fn view_froms(&self, kind: &FieldKind) -> Option<(String, String)> {
        self.view_from(kind, true).zip(self.view_from(kind, false))
    }

    /// Gets the path of the function that converts a field of the `kind` to its view.
    ///
    /// # Note
    /// - The function converts from a native type if `is_native` & from an encoded form if not.
    /// - A struct, a list, an array, a set, a map & an optional value have a view.
    /// - A field with a view is a native value in one form & a ref in the other.
    /// - A value & a string are the same in both forms.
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
