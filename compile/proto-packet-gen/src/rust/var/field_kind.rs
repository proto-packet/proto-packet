use crate::rust::{Form, ProjectContext, RustGenerator};
use proto_packet_tree::{GeneralType, QualifiedNameRef, TypeTag};

/// The kind of the type of a field, by how the generated code holds it.
#[must_use]
#[derive(Clone, Eq, PartialEq, Hash, Debug)]
pub(crate) enum FieldKind {
    /// A `Copy` value that is read and written whole. (ex: `u32`)
    Value,

    /// A string.
    String,

    /// An enum, as a `Copy` value stored as its tag number.
    Enum,

    /// A struct, a message or a variant, with a ref and a view of its own.
    TypeDec {
        /// The Rust path of the native type.
        path: String,

        /// The Rust path of the ref of the type.
        ref_path: String,

        /// The Rust path of the view of the type.
        view_path: String,

        /// The Rust path of the function that converts a form of the type to its view.
        view_from: String,
    },

    /// A list.
    List {
        /// The Rust type of the base element type.
        base: String,
    },

    /// An array.
    Array {
        /// The Rust type of the array.
        array: String,

        /// The Rust type of the base element type.
        base: String,

        /// The number of elements.
        len: u32,
    },

    /// A set.
    Set {
        /// The Rust type of the set.
        set: String,

        /// The Rust type of the base element type.
        base: String,
    },

    /// A map.
    Map {
        /// The Rust type of the map.
        map: String,

        /// The Rust type of a key.
        key: String,

        /// The Rust type of a value.
        value: String,
    },

    /// An optional value, a bitset or a `bigint`, read and written through its `Element` impl.
    ///
    /// # Note
    /// - An optional field of a struct is the kind of its base type, with a presence of its own.
    /// - An `option<option<u8>>` field is an `Element`, since its base type is optional.
    Element {
        /// The Rust type of the value.
        element: String,
    },
}

impl RustGenerator {
    //! Field Kinds

    /// Gets the kind of the `type_tag` of a field or a case, in the `project_context`.
    pub(crate) fn field_kind(
        &self,
        project_context: &ProjectContext,
        type_tag: &TypeTag,
    ) -> FieldKind {
        match type_tag {
            TypeTag::General(GeneralType::String) => FieldKind::String,
            TypeTag::General(GeneralType::Bitset | GeneralType::BigInt) => FieldKind::Element {
                element: self.rust_type(project_context, type_tag).to_string(),
            },
            TypeTag::Named(_) if project_context.layout().is_enum(type_tag) => FieldKind::Enum,
            TypeTag::Named(name) => self.named_field_kind(project_context, name.to_ref()),
            TypeTag::List { base } => FieldKind::List {
                base: self.rust_type(project_context, base).to_string(),
            },
            TypeTag::Array { len, base } => FieldKind::Array {
                array: self.rust_type(project_context, type_tag).to_string(),
                base: self.rust_type(project_context, base).to_string(),
                len: len.get(),
            },
            TypeTag::Set { base } => FieldKind::Set {
                set: self.rust_type(project_context, type_tag).to_string(),
                base: self.rust_type(project_context, base).to_string(),
            },
            TypeTag::Map { key, value } => FieldKind::Map {
                map: self.rust_type(project_context, type_tag).to_string(),
                key: self.rust_type(project_context, key).to_string(),
                value: self.rust_type(project_context, value).to_string(),
            },
            TypeTag::Option { .. } => FieldKind::Element {
                element: self.rust_type(project_context, type_tag).to_string(),
            },
            TypeTag::General(_)
            | TypeTag::Integer(_)
            | TypeTag::Float(_)
            | TypeTag::Fixed(_)
            | TypeTag::Probability(_)
            | TypeTag::Time(_) => FieldKind::Value,
        }
    }

    /// Gets the kind of a struct, a message or a variant with the linked `name`.
    fn named_field_kind(
        &self,
        project_context: &ProjectContext,
        name: QualifiedNameRef<'_>,
    ) -> FieldKind {
        let view_path: String = self.rust_form_path(project_context, name, Form::View);
        let is_from_type: bool = project_context.is_from_type(name);
        FieldKind::TypeDec {
            path: self.rust_named_path(project_context, name),
            ref_path: self.rust_form_path(project_context, name, Form::Ref),
            view_from: self.view_from_path(view_path.as_str(), is_from_type),
            view_path,
        }
    }
}
