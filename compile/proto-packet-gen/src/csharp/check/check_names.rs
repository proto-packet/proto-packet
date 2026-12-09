use crate::csharp::{CSharpGenerator, Namespaces};
use crate::{GenError, NameErrors};
use proto_packet_tree::{LinkedProject, SchemaFile, TypeDec, WithTypeName};

impl CSharpGenerator {
    //! Check Names

    /// Checks that the names of the linked `project` don't conflict in the generated code.
    ///
    /// # Note
    /// - A name that only conflicts with a generated name gets a trailing `_`. (ex: `Equals_`)
    pub(crate) fn check_names(&self, project: &LinkedProject) -> Result<(), GenError> {
        let _namespaces: Namespaces = self.namespaces(project)?;
        for (mod_path, schema_file) in project.schema_files() {
            let errors: NameErrors<'_> = NameErrors::new(Self::LANGUAGE, mod_path);
            self.check_type_names(errors, schema_file)?;
            for type_dec in schema_file.type_decs() {
                self.check_member_names(errors, type_dec)?;
            }
        }
        Ok(())
    }

    /// Checks that the types of the `schema_file` & their files don't have the same name.
    ///
    /// # Note
    /// - No class can be named like one of its members.
    /// - Each type declaration has many types. (see [Self::type_dec_idents])
    fn check_type_names(
        &self,
        errors: NameErrors<'_>,
        schema_file: &SchemaFile,
    ) -> Result<(), GenError> {
        let type_decs: &[TypeDec] = schema_file.type_decs();
        let is_reserved = |type_dec: &&TypeDec| self.is_reserved_type_ident(type_dec);
        if let Some(type_dec) = type_decs.iter().find(is_reserved) {
            return Err(errors.reserved_type(type_dec.type_name()));
        }
        errors.check_types(type_decs.iter().flat_map(|type_dec: &TypeDec| {
            self.type_dec_idents(type_dec)
                .into_iter()
                .map(|name: String| (type_dec.type_name(), name))
        }))?;
        errors.check_type_files(
            type_decs.iter().map(|type_dec: &TypeDec| {
                (type_dec.type_name(), self.type_dec_file_name(type_dec))
            }),
        )
    }
}
