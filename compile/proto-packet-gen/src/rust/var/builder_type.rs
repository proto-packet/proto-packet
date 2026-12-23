use crate::rust::{Form, ProjectContext, RustGenerator};
use proto_packet_tree::{GeneralType, QualifiedName, QualifiedNameRef, TypeTag};
use std::collections::BTreeSet;

impl RustGenerator {
    //! Constants

    /// The lifetime of the data that a builder borrows.
    pub(crate) const BUILDER_LIFETIME: &str = "'a";
}

impl RustGenerator {
    //! Builder Types

    /// Gets the type of a field or a case of the `type_tag` in a builder.
    ///
    /// # Note
    /// - A builder borrows the data it is written from.
    /// - Text is a `&str`.
    /// - A list, a set or a map is the `List`, the `Set` or the `Map` of the runtime.
    /// - A struct, a message or a variant is its own builder.
    /// - An enum and a struct that is `Copy` are the native type.
    /// - A native type is built as it is, without allocation.
    /// - An array is a borrow of an array of the sources of its values.
    /// - An optional value is a borrow of an `Option` of the source of its value.
    /// - The source of a value of a native type is the native value.
    /// - A boxed builder is a borrow of the builder, since a builder can't hold itself.
    /// - `is_boxed` is if the native type holds the value in a `Box`.
    pub(crate) fn builder_type(
        &self,
        project_context: &ProjectContext,
        type_tag: &TypeTag,
        is_boxed: bool,
    ) -> String {
        let lifetime: &str = Self::BUILDER_LIFETIME;
        match type_tag {
            TypeTag::Named(name) if is_boxed && !project_context.copy_types().contains(name) => {
                format!(
                    "&{lifetime} {}",
                    self.builder_element_type(project_context, type_tag)
                )
            }
            TypeTag::Array { len, base } => format!(
                "&{lifetime} [{}; {len}]",
                self.builder_element_type(project_context, base)
            ),
            TypeTag::Option { base } => format!(
                "&{lifetime} Option<{}>",
                self.builder_element_type(project_context, base)
            ),
            TypeTag::Set { base } => self.builder_set_type(project_context, base),
            TypeTag::Map { key, value } => self.builder_map_type(project_context, key, value),
            TypeTag::General(_)
            | TypeTag::Integer(_)
            | TypeTag::Float(_)
            | TypeTag::Fixed(_)
            | TypeTag::Probability(_)
            | TypeTag::Time(_)
            | TypeTag::Named(_)
            | TypeTag::List { .. } => self.builder_element_type(project_context, type_tag),
        }
    }

    /// Gets the type of an element of the `type_tag` in a list of a builder.
    ///
    /// # Note
    /// - An array, a set, a map and an optional value of native values are native.
    /// - A slice of native values is borrowed from the data as it is.
    /// - A value that isn't native is written from its sources.
    fn builder_element_type(&self, project_context: &ProjectContext, type_tag: &TypeTag) -> String {
        let lifetime: &str = Self::BUILDER_LIFETIME;
        if self.is_builder_native(project_context, type_tag) {
            return self.rust_type(project_context, type_tag).to_string();
        }
        match type_tag {
            TypeTag::General(GeneralType::String) => format!("&{lifetime} str"),
            TypeTag::General(GeneralType::Bitset | GeneralType::BigInt) => {
                format!("&{lifetime} {}", self.rust_type(project_context, type_tag))
            }
            TypeTag::Named(name) => self.builder_named_type(project_context, name.to_ref()),
            TypeTag::List { base } => format!(
                "{}::List<{lifetime}, {}>",
                Self::BUILD,
                self.builder_element_type(project_context, base)
            ),
            TypeTag::Array { .. } | TypeTag::Option { .. } => {
                self.builder_type(project_context, type_tag, false)
            }
            TypeTag::Set { base } => self.builder_set_type(project_context, base),
            TypeTag::Map { key, value } => self.builder_map_type(project_context, key, value),
            TypeTag::General(_)
            | TypeTag::Integer(_)
            | TypeTag::Float(_)
            | TypeTag::Fixed(_)
            | TypeTag::Probability(_)
            | TypeTag::Time(_) => self.rust_type(project_context, type_tag).to_string(),
        }
    }

    /// Gets the builder of the struct, the message or the variant with the linked `name`.
    ///
    /// # Note
    /// - A builder that borrows data has the lifetime of the data.
    fn builder_named_type(
        &self,
        project_context: &ProjectContext,
        name: QualifiedNameRef<'_>,
    ) -> String {
        let path: String = self.rust_form_path(project_context, name, Form::Builder);
        if project_context.is_builder_borrowed(name) {
            format!("{path}<{}>", Self::BUILDER_LIFETIME)
        } else {
            path
        }
    }

    /// Gets the type of a set of the `base` type in a builder, as a runtime `Set`.
    fn builder_set_type(&self, project_context: &ProjectContext, base: &TypeTag) -> String {
        format!(
            "{}::Set<{}, {}>",
            Self::BUILD,
            Self::BUILDER_LIFETIME,
            self.builder_key_type(project_context, base)
        )
    }

    /// Gets the type of a map of the `key` and the `value` in a builder, as a runtime `Map`.
    fn builder_map_type(
        &self,
        project_context: &ProjectContext,
        key: &TypeTag,
        value: &TypeTag,
    ) -> String {
        format!(
            "{}::Map<{}, {}, {}>",
            Self::BUILD,
            Self::BUILDER_LIFETIME,
            self.builder_key_type(project_context, key),
            self.builder_element_type(project_context, value)
        )
    }

    /// Gets the type of a key of a map or an element of a set of the `type_tag`, in a builder.
    ///
    /// # Note
    /// - A key is in the order of its type.
    /// - A `&str` is in the order of text, and a native value is in the order of any other type.
    /// - A key is never a builder.
    fn builder_key_type(&self, project_context: &ProjectContext, type_tag: &TypeTag) -> String {
        match type_tag {
            TypeTag::General(GeneralType::String) => format!("&{} str", Self::BUILDER_LIFETIME),
            _ => self.rust_type(project_context, type_tag).to_string(),
        }
    }

    /// Checks if a value of the `type_tag` is its native value in a builder.
    ///
    /// # Note
    /// - A native value needs no allocation.
    fn is_builder_native(&self, project_context: &ProjectContext, type_tag: &TypeTag) -> bool {
        match type_tag {
            TypeTag::General(GeneralType::String | GeneralType::Bitset | GeneralType::BigInt)
            | TypeTag::List { .. } => false,
            TypeTag::General(_)
            | TypeTag::Integer(_)
            | TypeTag::Float(_)
            | TypeTag::Fixed(_)
            | TypeTag::Probability(_)
            | TypeTag::Time(_) => true,
            TypeTag::Named(name) => project_context.copy_types().contains(name),
            TypeTag::Array { base, .. } | TypeTag::Set { base } | TypeTag::Option { base } => {
                self.is_builder_native(project_context, base)
            }
            TypeTag::Map { key, value } => {
                self.is_builder_native(project_context, key)
                    && self.is_builder_native(project_context, value)
            }
        }
    }

    /// Checks if a field or a case of the `type_tag` in a builder borrows data.
    ///
    /// # Note
    /// - `is_boxed` is if the schema boxes the field or the case.
    /// - The `copy_types` are the names of the types whose native type is `Copy`.
    /// - The `borrowed` are the names of the types whose builders borrow.
    pub(crate) fn is_builder_member_borrowed(
        &self,
        copy_types: &BTreeSet<QualifiedName>,
        borrowed: &BTreeSet<QualifiedName>,
        type_tag: &TypeTag,
        is_boxed: bool,
    ) -> bool {
        match type_tag {
            TypeTag::General(GeneralType::String | GeneralType::Bitset | GeneralType::BigInt) => {
                true
            }
            TypeTag::General(_)
            | TypeTag::Integer(_)
            | TypeTag::Float(_)
            | TypeTag::Fixed(_)
            | TypeTag::Probability(_)
            | TypeTag::Time(_) => false,
            TypeTag::Named(name) if copy_types.contains(name) => false,
            TypeTag::Named(name) => is_boxed || borrowed.contains(name),
            TypeTag::List { .. }
            | TypeTag::Array { .. }
            | TypeTag::Set { .. }
            | TypeTag::Map { .. }
            | TypeTag::Option { .. } => true,
        }
    }
}
