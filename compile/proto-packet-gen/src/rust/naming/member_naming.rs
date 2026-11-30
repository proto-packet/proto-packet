use crate::rust::{RustGenerator, TypedField};
use proto_packet_tree::TypeTag;

impl RustGenerator {
    //! Member Naming

    /// Gets the Rust identifier of the getter of the `field`.
    ///
    /// # Note
    /// - A getter named like a function of the generated types gets a trailing `_`. (ex: `new_`)
    pub(crate) fn getter_ident<F>(&self, field: &F) -> String
    where
        F: TypedField,
    {
        if self.is_function_name(field.rust_name()) {
            format!("{}_", field.rust_name())
        } else {
            field.ident().to_string()
        }
    }

    /// Gets the Rust identifier of the setter of the `field`.
    pub(crate) fn setter_ident<F>(&self, field: &F) -> String
    where
        F: TypedField,
    {
        format!("set_{}", field.rust_name())
    }

    /// Gets the Rust identifier of the builder setter of the `field`.
    pub(crate) fn builder_ident<F>(&self, field: &F) -> String
    where
        F: TypedField,
    {
        format!("with_{}", field.rust_name())
    }

    /// Gets the Rust identifier of the getter of the field with the `field_name`.
    ///
    /// # Note
    /// - A getter named like a function of the generated types gets a trailing `_`. (ex: `new_`)
    pub(crate) fn field_getter_ident(&self, field_name: &str) -> String {
        if self.is_function_name(field_name) {
            format!("{field_name}_")
        } else {
            self.ident(field_name)
        }
    }

    /// Gets the Rust identifier of the getter of the case with the `case_name`. (ex: `as_one`)
    ///
    /// # Note
    /// - A getter named like a function of the generated types gets a trailing `_`.
    pub(crate) fn case_getter_ident(&self, case_name: &str) -> String {
        let getter: String = format!("as_{}", self.snake_case(case_name));
        if self.is_function_name(getter.as_str()) {
            format!("{getter}_")
        } else {
            getter
        }
    }

    /// Gets the names of the element setters of a field with the `rust_name` & the `type_tag`.
    ///
    /// # Note
    /// - The element setter of a list named `names` is `set_names_at`.
    pub(crate) fn element_setter_idents(&self, rust_name: &str, type_tag: &TypeTag) -> Vec<String> {
        match type_tag {
            TypeTag::List { .. } | TypeTag::Array { .. } => vec![format!("set_{rust_name}_at")],
            TypeTag::Map { .. } => vec![
                format!("set_{rust_name}_entry"),
                format!("remove_{rust_name}_entry"),
            ],
            _ => Vec::default(),
        }
    }
}
