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

    /// Checks that the types of the `schema_file` & their codecs & files don't have the same name.
    ///
    /// # Note
    /// - No class can be named like one of its members.
    /// - A service has no generated code, so it has no name.
    fn check_type_names(
        &self,
        errors: NameErrors<'_>,
        schema_file: &SchemaFile,
    ) -> Result<(), GenError> {
        let type_decs: Vec<&TypeDec> = schema_file
            .type_decs()
            .iter()
            .filter(|type_dec: &&TypeDec| !matches!(type_dec, TypeDec::Service(_)))
            .collect();
        let is_reserved = |type_dec: &&&TypeDec| self.is_reserved_type_ident(type_dec);
        if let Some(type_dec) = type_decs.iter().find(is_reserved) {
            return Err(errors.reserved_type(type_dec.type_name()));
        }
        errors.check_types(type_decs.iter().flat_map(|type_dec: &&TypeDec| {
            let type_ident: &str = self.type_ident(*type_dec);
            [type_ident.to_string(), self.codec_ident(type_ident)]
                .map(|name: String| (type_dec.type_name(), name))
        }))?;
        errors.check_type_files(
            type_decs.iter().map(|type_dec: &&TypeDec| {
                (type_dec.type_name(), self.type_dec_file_name(type_dec))
            }),
        )
    }
}
