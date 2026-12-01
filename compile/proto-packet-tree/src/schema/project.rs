use crate::{
    ModPath, QualifiedName, QualifiedNameRef, SchemaFile, TreeError, TypeDec, WithTypeName,
};
use std::collections::BTreeMap;

/// A project.
///
/// # Contract
/// - No two schema files have the same mod path.
#[must_use]
#[derive(Clone, Eq, PartialEq, Hash, Debug, Default)]
pub struct Project {
    schema_files: BTreeMap<ModPath, SchemaFile>,
}

impl Project {
    //! Schema Files

    /// Gets the schema files with their mod paths.
    pub fn schema_files(&self) -> impl Iterator<Item = (&ModPath, &SchemaFile)> {
        self.schema_files.iter()
    }

    /// Gets the mutable schema files with their mod paths.
    pub fn schema_files_mut(&mut self) -> impl Iterator<Item = (&ModPath, &mut SchemaFile)> {
        self.schema_files.iter_mut()
    }

    /// Gets the schema file with the `mod_path`.
    pub fn schema_file_with_mod_path(&self, mod_path: &str) -> Option<&SchemaFile> {
        self.schema_files.get(mod_path)
    }

    /// Adds the `schema_file` with the `mod_path`.
    pub fn add_schema_file(
        &mut self,
        mod_path: ModPath,
        schema_file: SchemaFile,
    ) -> Result<(), TreeError> {
        if self.schema_files.contains_key(&mod_path) {
            return Err(TreeError::DuplicateModPath { mod_path });
        }
        self.schema_files.insert(mod_path, schema_file);
        Ok(())
    }
}

impl Project {
    //! Type Declarations

    /// Gets each type declaration with its qualified name.
    pub fn type_decs(&self) -> impl Iterator<Item = (QualifiedName, &TypeDec)> {
        self.schema_files()
            .flat_map(|(mod_path, schema_file): (&ModPath, &SchemaFile)| {
                schema_file.type_decs().iter().map(|type_dec: &TypeDec| {
                    let name: QualifiedName =
                        QualifiedName::from_parts(mod_path.to_ref(), type_dec.type_name());
                    (name, type_dec)
                })
            })
    }

    /// Gets the type declaration with the qualified `name`.
    pub fn type_dec_with_name(&self, name: QualifiedNameRef<'_>) -> Option<&TypeDec> {
        self.schema_file_with_mod_path(name.mod_path()?.value())?
            .type_dec_with_name(name.type_name().value())
    }
}
