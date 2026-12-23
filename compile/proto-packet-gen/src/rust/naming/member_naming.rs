use crate::rust::{RustGenerator, TypedField};
use crate::{escape, snake_case};
use proto_packet_tree::{TypeTag, WithCallName, WithConfig};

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
            escape(field.rust_name(), true)
        } else {
            field.ident().to_string()
        }
    }

    /// Gets the Rust identifier of the setter of the `field`.
    pub(crate) fn setter_ident<F>(&self, field: &F) -> String
    where
        F: TypedField,
    {
        self.field_setter_ident(field.rust_name())
    }

    /// Gets the Rust identifier of the builder setter of the `field`.
    pub(crate) fn builder_ident<F>(&self, field: &F) -> String
    where
        F: TypedField,
    {
        self.field_builder_ident(field.rust_name())
    }

    /// Gets the Rust identifier of the getter of the field with the `field_name`.
    ///
    /// # Note
    /// - A getter named like a function of the generated types gets a trailing `_`. (ex: `new_`)
    pub(crate) fn field_getter_ident(&self, field_name: &str) -> String {
        if self.is_function_name(field_name) {
            escape(field_name, true)
        } else {
            self.ident(field_name)
        }
    }

    /// Gets the Rust identifier of the setter of the field with the `rust_name`.
    pub(crate) fn field_setter_ident(&self, rust_name: &str) -> String {
        format!("set_{rust_name}")
    }

    /// Gets the Rust identifier of the function that clears the `field` in a buf.
    pub(crate) fn clear_ident<F>(&self, field: &F) -> String
    where
        F: TypedField,
    {
        self.field_clear_ident(field.rust_name())
    }

    /// Gets the Rust identifier of the function that clears the field with the `rust_name`.
    pub(crate) fn field_clear_ident(&self, rust_name: &str) -> String {
        format!("clear_{rust_name}")
    }

    /// Gets the Rust identifier of the builder setter of the field with the `rust_name`.
    pub(crate) fn field_builder_ident(&self, rust_name: &str) -> String {
        format!("with_{rust_name}")
    }

    /// Gets the Rust identifier of the setter of the case with the `case_name` in a buf.
    pub(crate) fn case_setter_ident(&self, case_name: &str) -> String {
        format!("set_{}", snake_case(case_name))
    }

    /// Gets the Rust identifier of the getter of the case with the `case_name`. (ex: `as_one`)
    ///
    /// # Note
    /// - A getter named like a function of the generated types gets a trailing `_`.
    pub(crate) fn case_getter_ident(&self, case_name: &str) -> String {
        self.case_function_ident("as", case_name)
    }

    /// Gets the Rust identifier of the check of the case with the `case_name`. (ex: `is_none`)
    ///
    /// # Note
    /// - A case without a value has a check, not a getter.
    /// - A check named like a function of the generated types gets a trailing `_`.
    pub(crate) fn case_check_ident(&self, case_name: &str) -> String {
        self.case_function_ident("is", case_name)
    }

    /// Gets the Rust identifier of the function of the case with the `case_name` and the `prefix`.
    fn case_function_ident(&self, prefix: &str, case_name: &str) -> String {
        let function: String = format!("{prefix}_{}", snake_case(case_name));
        escape(function.as_str(), self.is_function_name(function.as_str()))
    }

    /// Gets the Rust identifier of the element setter of the collection `field`.
    ///
    /// # Note
    /// - The element setter of a set is its element adder.
    pub(crate) fn element_setter_ident<F>(&self, field: &F) -> String
    where
        F: TypedField,
    {
        self.field_element_setter_ident(field.rust_name(), field.type_tag())
    }

    /// Gets the Rust identifier of the entry remover of the map `field`.
    pub(crate) fn entry_remover_ident<F>(&self, field: &F) -> String
    where
        F: TypedField,
    {
        self.field_entry_remover_ident(field.rust_name())
    }

    /// Gets the Rust identifier of the element remover of the set `field`.
    pub(crate) fn element_remover_ident<F>(&self, field: &F) -> String
    where
        F: TypedField,
    {
        self.field_element_remover_ident(field.rust_name())
    }

    /// Gets the Rust identifiers of the element functions of a field with the `rust_name`.
    ///
    /// # Note
    /// - A list or an array has an element setter, and a map has an entry setter and an entry
    ///   remover.
    /// - A set has an element adder and an element remover.
    pub(crate) fn element_setter_idents(&self, rust_name: &str, type_tag: &TypeTag) -> Vec<String> {
        match type_tag {
            TypeTag::List { .. } | TypeTag::Array { .. } => {
                vec![self.field_element_setter_ident(rust_name, type_tag)]
            }
            TypeTag::Set { .. } => vec![
                self.field_element_setter_ident(rust_name, type_tag),
                self.field_element_remover_ident(rust_name),
            ],
            TypeTag::Map { .. } => vec![
                self.field_element_setter_ident(rust_name, type_tag),
                self.field_entry_remover_ident(rust_name),
            ],
            _ => Vec::default(),
        }
    }

    /// Gets the Rust identifier of the element setter of a field with the `rust_name`.
    ///
    /// # Note
    /// - The element setter of a list named `names` is `set_names_at`.
    /// - The entry setter of a map named `names` is `set_names_entry`.
    /// - The element adder of a set named `names` is `add_names_element`.
    fn field_element_setter_ident(&self, rust_name: &str, type_tag: &TypeTag) -> String {
        match type_tag {
            TypeTag::Set { .. } => format!("add_{rust_name}_element"),
            TypeTag::Map { .. } => format!("set_{rust_name}_entry"),
            _ => format!("set_{rust_name}_at"),
        }
    }

    /// Gets the Rust identifier of the element remover of a set field with the `rust_name`.
    fn field_element_remover_ident(&self, rust_name: &str) -> String {
        format!("remove_{rust_name}_element")
    }

    /// Gets the Rust identifier of the entry remover of a map field with the `rust_name`.
    fn field_entry_remover_ident(&self, rust_name: &str) -> String {
        format!("remove_{rust_name}_entry")
    }
}

impl RustGenerator {
    //! Call Naming

    /// Gets the Rust identifier of the function of the `call` or the sub-service.
    ///
    /// # Note
    /// - A call named like a client method or blanket trait method gets a trailing `_`.
    pub(crate) fn call_ident<C>(&self, call: &C) -> String
    where
        C: WithCallName + WithConfig,
    {
        let name: &str = Self::LANGUAGE.call_name(call);
        if name == Self::CONSTRUCTOR
            || matches!(name, "into" | "try_into" | "transport" | "into_transport")
        {
            escape(name, true)
        } else {
            self.ident(name)
        }
    }
}
