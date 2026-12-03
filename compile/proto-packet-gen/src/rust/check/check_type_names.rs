use crate::GenError;
use crate::rust::{Form, RustGenerator};
use proto_packet_tree::{ModPath, SchemaFile, TypeDec, TypeNameRef, WithTypeName};
use std::collections::BTreeMap;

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
        let mut names: BTreeMap<String, TypeNameRef<'_>> = BTreeMap::default();
        for type_dec in schema_file.type_decs() {
            self.check_reserved_type_name(mod_path, type_dec)?;
            let type_name: TypeNameRef<'_> = type_dec.type_name();
            for generated in self.type_dec_names(type_dec) {
                if let Some(first) = names.get(&generated) {
                    return Err(GenError::TypeNameConflict {
                        language: Self::LANGUAGE,
                        mod_path: mod_path.clone(),
                        first: first.into_owned(),
                        second: type_name.into_owned(),
                        name: generated,
                    });
                }
                names.insert(generated, type_name);
            }
        }
        Ok(())
    }

    /// Checks that the `type_dec` isn't named like a type of the Rust prelude.
    fn check_reserved_type_name(
        &self,
        mod_path: &ModPath,
        type_dec: &TypeDec,
    ) -> Result<(), GenError> {
        if self.is_prelude_type(self.type_rust_name(type_dec)) {
            Err(GenError::ReservedTypeName {
                language: Self::LANGUAGE,
                mod_path: mod_path.clone(),
                type_name: type_dec.type_name().into_owned(),
            })
        } else {
            Ok(())
        }
    }

    /// Gets the names the `type_dec` makes in the module of its schema file.
    ///
    /// # Note
    /// - The names are of its types & of its own module.
    /// - A service also makes its wrapper.
    fn type_dec_names(&self, type_dec: &TypeDec) -> Vec<String> {
        let type_name: &str = self.type_rust_name(type_dec);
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
            TypeDec::Service(_) => names.push(self.service_wrapper_type_ident(type_name)),
            TypeDec::Struct(_) | TypeDec::Message(_) | TypeDec::Enum(_) => {}
        }
        names.push(self.type_dec_mod_ident(type_name));
        names
    }
}
