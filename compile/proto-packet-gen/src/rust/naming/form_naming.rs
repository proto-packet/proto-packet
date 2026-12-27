use crate::rust::{Form, ProjectContext, RustGenerator, TypeDecContext};
use crate::snake_case;
use proto_packet_tree::{QualifiedNameRef, TypeDec};

impl RustGenerator {
    //! Forms

    /// Gets the forms of the `type_dec` that are generated.
    pub(crate) fn type_dec_forms(&self, type_dec: &TypeDec) -> impl Iterator<Item = Form> {
        self.generated_forms(match type_dec {
            TypeDec::Struct(_) => &Form::STRUCT,
            TypeDec::Message(_) => &Form::MESSAGE,
            TypeDec::Enum(_) => &Form::ENUM,
            TypeDec::Variant(_) => &Form::VARIANT,
            TypeDec::Service(_) => &Form::SERVICE,
        })
    }

    /// Gets the ones of the `forms` that are generated, which leaves out the writers if they're off.
    pub(crate) fn generated_forms(&self, forms: &'static [Form]) -> impl Iterator<Item = Form> {
        let has_writers: bool = self.has_writers();
        forms
            .iter()
            .copied()
            .filter(move |form: &Form| has_writers || !form.is_writer())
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
        let snake_case: String = snake_case(type_name);
        self.mod_ident(format!("{snake_case}{}", form.file_suffix()).as_str())
    }

    /// Gets the Rust identifier of the cases of the `form` of a variant. (ex: `ShapeRefCase`)
    pub(crate) fn variant_case_ident(&self, type_name: &str, form: Form) -> String {
        self.ident(format!("{type_name}{}Case", form.type_suffix()).as_str())
    }
}

impl RustGenerator {
    //! Form Paths

    /// Gets the Rust path of the native type of the type with the linked `name`.
    pub(crate) fn rust_named_path(
        &self,
        project_context: &ProjectContext,
        name: QualifiedNameRef<'_>,
    ) -> String {
        self.rust_form_path(project_context, name, Form::Native)
    }

    /// Gets the Rust path of the `form` of the type with the linked `name`.
    pub(crate) fn rust_form_path(
        &self,
        project_context: &ProjectContext,
        name: QualifiedNameRef<'_>,
        form: Form,
    ) -> String {
        let ident: String = self.form_type_ident(project_context.type_rust_name(name), form);
        self.rust_type_path(project_context, name, ident.as_str())
    }

    /// Gets the Rust path of the type with the `ident` that is made from the type with the linked
    /// `name`.
    ///
    /// # Note
    /// - The module of a schema file is the path of its mod names from the root of the crate.
    /// - A type of a dependency is in the crate with the name of its mod. (ex: `::core::money`)
    pub(crate) fn rust_type_path(
        &self,
        project_context: &ProjectContext,
        name: QualifiedNameRef<'_>,
        ident: &str,
    ) -> String {
        let mut path: String = if project_context.is_dependency_type(name) {
            String::default()
        } else {
            "crate".to_string()
        };
        if let Some(mod_path) = name.mod_path() {
            for mod_name in mod_path.mod_names() {
                path.push_str("::");
                path.push_str(self.mod_ident(mod_name.value()).as_str());
            }
        }
        path.push_str("::");
        path.push_str(ident);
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
}
