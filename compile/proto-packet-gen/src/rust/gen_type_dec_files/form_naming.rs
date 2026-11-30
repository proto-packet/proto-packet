use crate::rust::{Form, RustGenerator, TypeDecContext, TypedField};
use proto_packet_tree::{TypeDec, TypeTag};

impl RustGenerator {
    //! Constants

    /// The name of the case for a tag number an enum or a variant has no case for.
    pub(crate) const UNRECOGNIZED: &str = "Unrecognized";
}

impl RustGenerator {
    //! Forms

    /// Gets the forms of the `type_dec`.
    pub(crate) fn type_dec_forms(&self, type_dec: &TypeDec) -> &'static [Form] {
        match type_dec {
            TypeDec::Struct(_) => &Form::ALL,
            TypeDec::Message(_) => &Form::MESSAGE,
            TypeDec::Enum(_) => &Form::ONE_FILE,
            TypeDec::Variant(_) => &Form::VARIANT,
        }
    }

    /// Gets the Rust identifier of the module of each form of the `type_dec`.
    pub(crate) fn type_dec_file_mod_idents(&self, type_dec: &TypeDec) -> Vec<String> {
        let type_name: &str = self.type_dec_rust_name(type_dec);
        self.type_dec_forms(type_dec)
            .iter()
            .map(|form: &Form| self.form_mod_ident(type_name, *form))
            .collect()
    }
}

impl RustGenerator {
    //! Form Naming

    /// Gets the Rust identifier of the type of the `form` of the type declaration.
    pub(crate) fn form_ident<C>(&self, context: &C, form: Form) -> String
    where
        C: TypeDecContext,
    {
        self.form_type_ident(context.rust_name(), form)
    }

    /// Gets the Rust identifier of the type of the `form` of the type with the `type_name`.
    pub(crate) fn form_type_ident(&self, type_name: &str, form: Form) -> String {
        self.ident(format!("{type_name}{}", form.type_suffix()).as_str())
    }

    /// Gets the Rust identifier of the module of the `form` of the type with the `type_name`.
    pub(crate) fn form_mod_ident(&self, type_name: &str, form: Form) -> String {
        let snake_case: String = self.snake_case(type_name);
        self.mod_ident(format!("{snake_case}{}", form.file_suffix()).as_str())
    }

    /// Gets the Rust identifier of the cases of the `form` of a variant. (ex: `ShapeRefCase`)
    pub(crate) fn variant_case_ident(&self, type_name: &str, form: Form) -> String {
        self.ident(format!("{type_name}{}Case", form.type_suffix()).as_str())
    }
}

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
