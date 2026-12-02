use crate::rust::{FieldKind, Form, ProjectContext, RustGenerator};
use code_gen::rust::{RustPrimitive, RustType};
use proto_packet_tree::{
    FloatType, GeneralType, IntegerType, QualifiedName, QualifiedNameRef, TimeType, TypeTag,
};
use std::collections::BTreeSet;

impl RustGenerator {
    //! Rust Types

    /// Gets the Rust type of the `type_tag`.
    pub(crate) fn rust_type(&self, type_tag: &TypeTag) -> RustType {
        match type_tag {
            TypeTag::General(general) => self.rust_general(*general),
            TypeTag::Integer(integer) => self.rust_integer(*integer),
            TypeTag::Float(float) => self.rust_float(*float),
            TypeTag::Time(time) => self.rust_time(*time),
            TypeTag::Named(name) => RustType::from(self.rust_named_path(name.to_ref())),
            TypeTag::List { base } => self.rust_type(base).to_vec(),
            TypeTag::Array { len, base } => {
                RustType::from(format!("[{}; {len}]", self.rust_type(base)))
            }
            TypeTag::Set { base } => RustType::from(format!(
                "std::collections::BTreeSet<{}>",
                self.rust_type(base)
            )),
            TypeTag::Map { key, value } => RustType::from(format!(
                "std::collections::BTreeMap<{}, {}>",
                self.rust_type(key),
                self.rust_type(value)
            )),
            TypeTag::Option { base } => self.rust_type(base).to_option(),
        }
    }

    /// Gets the Rust type of the `time` type, from the runtime.
    fn rust_time(&self, time: TimeType) -> RustType {
        let name: &str = match time {
            TimeType::Nanotime => "Nanotime",
            TimeType::Microtime => "Microtime",
            TimeType::Millitime => "Millitime",
            TimeType::Date => "Date",
            TimeType::Duration => "Duration",
            TimeType::TimeOfDay => "TimeOfDay",
        };
        RustType::from(format!("{}::{name}", Self::TYPES))
    }

    /// Gets the Rust type of the `general` type.
    fn rust_general(&self, general: GeneralType) -> RustType {
        match general {
            GeneralType::Boolean => RustPrimitive::Boolean.into(),
            GeneralType::Uuid => RustType::from(format!("{}::Uuid", Self::TYPES)),
            GeneralType::Character => RustPrimitive::Character.into(),
            GeneralType::String => RustType::from("String"),
            GeneralType::Bitset => RustType::from(format!("{}::Bitset", Self::TYPES)),
        }
    }

    /// Gets the Rust type of the `integer` type.
    fn rust_integer(&self, integer: IntegerType) -> RustType {
        match integer {
            IntegerType::UnsignedInt8 => RustPrimitive::UnsignedInt8.into(),
            IntegerType::UnsignedInt16 => RustPrimitive::UnsignedInt16.into(),
            IntegerType::UnsignedInt32 => RustPrimitive::UnsignedInt32.into(),
            IntegerType::UnsignedInt64 => RustPrimitive::UnsignedInt64.into(),
            IntegerType::UnsignedInt128 => RustPrimitive::UnsignedInt128.into(),
            IntegerType::SignedInt8 => RustPrimitive::SignedInt8.into(),
            IntegerType::SignedInt16 => RustPrimitive::SignedInt16.into(),
            IntegerType::SignedInt32 => RustPrimitive::SignedInt32.into(),
            IntegerType::SignedInt64 => RustPrimitive::SignedInt64.into(),
            IntegerType::SignedInt128 => RustPrimitive::SignedInt128.into(),
        }
    }

    /// Gets the Rust type of the `float` type, from the runtime.
    ///
    /// # Note
    /// - A float of the runtime is normalized, so it has one NaN & one zero.
    fn rust_float(&self, float: FloatType) -> RustType {
        let name: &str = match float {
            FloatType::Float32 => "Float32",
            FloatType::Float64 => "Float64",
        };
        RustType::from(format!("{}::{name}", Self::TYPES))
    }

    /// Gets the Rust path of the native type of the type with the linked `name`.
    fn rust_named_path(&self, name: QualifiedNameRef<'_>) -> String {
        self.rust_form_path(name, Form::Native)
    }

    /// Gets the Rust path of the `form` of the type with the linked `name`.
    ///
    /// # Note
    /// - The module of a schema file is the path of its mod names from the root of the crate.
    pub(crate) fn rust_form_path(&self, name: QualifiedNameRef<'_>, form: Form) -> String {
        let mut path: String = "crate".to_string();
        if let Some(mod_path) = name.mod_path() {
            for mod_name in mod_path.mod_names() {
                path.push_str("::");
                path.push_str(self.mod_ident(mod_name.value()).as_str());
            }
        }
        path.push_str("::");
        path.push_str(&self.form_type_ident(self.named_rust_name(name), form));
        path
    }

    /// Gets the Rust path of the function that converts a form to the view at the `view_path`.
    ///
    /// # Note
    /// - A type with a field named `from` has a getter named `from`.
    /// - A `from` call through the view would find the getter first, so the path names `From`.
    pub(crate) fn view_from_path(&self, view_path: &str, is_from_type: bool) -> String {
        if is_from_type {
            format!("<{view_path}<'_> as From<_>>::from")
        } else {
            format!("{view_path}::from")
        }
    }

    /// Gets the kind of the `type_tag` of a field or a case, in the `project_context`.
    pub(crate) fn field_kind(
        &self,
        project_context: &ProjectContext,
        type_tag: &TypeTag,
    ) -> FieldKind {
        match type_tag {
            TypeTag::General(GeneralType::String) => FieldKind::String,
            TypeTag::General(GeneralType::Bitset) => FieldKind::Element {
                element: self.rust_type(type_tag).to_string(),
            },
            TypeTag::Named(_) if project_context.layout().is_enum(type_tag) => FieldKind::Enum,
            TypeTag::Named(name) => {
                let view_path: String = self.rust_form_path(name.to_ref(), Form::View);
                let is_from_type: bool = project_context.is_from_type(name.to_ref());
                FieldKind::TypeDec {
                    path: self.rust_named_path(name.to_ref()),
                    ref_path: self.rust_form_path(name.to_ref(), Form::Ref),
                    view_from: self.view_from_path(view_path.as_str(), is_from_type),
                    view_path,
                }
            }
            TypeTag::List { base } => FieldKind::List {
                base: self.rust_type(base).to_string(),
            },
            TypeTag::Array { len, base } => FieldKind::Array {
                array: self.rust_type(type_tag).to_string(),
                base: self.rust_type(base).to_string(),
                len: len.get(),
            },
            TypeTag::Set { base } => FieldKind::Set {
                set: self.rust_type(type_tag).to_string(),
                base: self.rust_type(base).to_string(),
            },
            TypeTag::Map { key, value } => FieldKind::Map {
                map: self.rust_type(type_tag).to_string(),
                key: self.rust_type(key).to_string(),
                value: self.rust_type(value).to_string(),
            },
            TypeTag::Option { .. } => FieldKind::Element {
                element: self.rust_type(type_tag).to_string(),
            },
            TypeTag::General(_) | TypeTag::Integer(_) | TypeTag::Float(_) | TypeTag::Time(_) => {
                FieldKind::Value
            }
        }
    }

    /// Checks if the native type holds a field or a case of the `type_tag` in a `Box`.
    ///
    /// # Note
    /// - `is_boxed` is if the schema boxes the field or the case.
    /// - An enum is never held in a `Box`, since it is small & can't hold itself.
    pub(crate) fn is_field_boxed(
        &self,
        project_context: &ProjectContext,
        is_boxed: bool,
        type_tag: &TypeTag,
    ) -> bool {
        let base: &TypeTag = match type_tag {
            TypeTag::Option { base } => base,
            _ => type_tag,
        };
        is_boxed && !project_context.layout().is_enum(base)
    }

    /// Checks if the Rust type of the `type_tag` is `Copy`.
    ///
    /// # Note
    /// - The `copy_types` are the names of the structs & the enums that are `Copy`.
    pub(crate) fn is_type_copy(
        &self,
        copy_types: &BTreeSet<QualifiedName>,
        type_tag: &TypeTag,
    ) -> bool {
        match type_tag {
            TypeTag::General(GeneralType::Boolean | GeneralType::Uuid | GeneralType::Character) => {
                true
            }
            TypeTag::General(GeneralType::String | GeneralType::Bitset) => false,
            TypeTag::Integer(_) | TypeTag::Float(_) | TypeTag::Time(_) => true,
            TypeTag::Named(name) => copy_types.contains(name.value()),
            TypeTag::List { .. } | TypeTag::Set { .. } | TypeTag::Map { .. } => false,
            TypeTag::Array { base, .. } | TypeTag::Option { base } => {
                self.is_type_copy(copy_types, base)
            }
        }
    }
}
