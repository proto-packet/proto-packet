use crate::rust::{Form, RustGenerator};
use crate::{GenError, NameErrors};
use proto_packet_tree::{ModPath, SchemaFile, TypeDec, WithTypeName};

impl RustGenerator {
    //! Check Type Names

    /// Checks that the types of the `schema_file` don't make the same name.
    ///
    /// # Note
    /// - No type can be named like a type of the Rust prelude.
    /// - The names are made from the names of the types in Rust.
    /// - An error has the names of the types in the schema.
    pub(crate) fn check_type_names(
        &self,
        mod_path: &ModPath,
        schema_file: &SchemaFile,
    ) -> Result<(), GenError> {
        let errors: NameErrors<'_> = NameErrors::new(Self::LANGUAGE, mod_path);
        let type_decs: &[TypeDec] = schema_file.type_decs();
        if let Some(type_dec) = type_decs.iter().find(|type_dec: &&TypeDec| {
            self.type_dec_names(type_dec)
                .iter()
                .any(|name: &String| self.is_prelude_type(name.as_str()))
        }) {
            return Err(errors.reserved_type(type_dec.type_name()));
        }
        errors.check_types(type_decs.iter().flat_map(|type_dec: &TypeDec| {
            self.type_dec_names(type_dec)
                .into_iter()
                .map(|name: String| (type_dec.type_name(), name))
        }))
    }

    /// Gets the names the `type_dec` makes in the module of its schema file.
    ///
    /// # Note
    /// - The names are of its types and of its own module.
    /// - A service also makes its wrapper and its client.
    fn type_dec_names(&self, type_dec: &TypeDec) -> Vec<String> {
        let type_name: &str = Self::LANGUAGE.type_name(type_dec);
        let mut names: Vec<String> = self
            .type_dec_forms(type_dec)
            .iter()
            .map(|form: &Form| self.form_type_ident(type_name, *form))
            .collect();
        match type_dec {
            TypeDec::Variant(_) => {
                for form in [Form::Ref, Form::View] {
                    names.push(self.variant_case_ident(type_name, form));
                }
            }
            TypeDec::Service(_) => {
                names.push(self.service_wrapper_type_ident(type_name));
                names.push(self.service_client_type_ident(type_name));
            }
            TypeDec::Struct(_) | TypeDec::Message(_) | TypeDec::Enum(_) => {}
        }
        names.push(self.type_dec_mod_ident(type_name));
        names
    }
}
