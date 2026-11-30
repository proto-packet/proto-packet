use crate::rust::{Form, RustGenerator, TypeDecContext};
use proto_packet_tree::TypeDec;

impl RustGenerator {
    //! Forms

    /// Gets the forms of the `type_dec`.
    pub(crate) fn type_dec_forms(&self, type_dec: &TypeDec) -> &'static [Form] {
        match type_dec {
            TypeDec::Struct(_) => &Form::STRUCT,
            TypeDec::Message(_) => &Form::MESSAGE,
            TypeDec::Enum(_) => &Form::ENUM,
            TypeDec::Variant(_) => &Form::VARIANT,
            TypeDec::Service(_) => &Form::SERVICE,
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
