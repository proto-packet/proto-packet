use crate::{Import, TreeError, TypeDec, TypeTag, WithTypeName};

/// A schema file.
///
/// # Contract
/// - No two imports have the same type name.
/// - No two type declarations have the same name.
/// - No import has the type name of a type declaration.
#[must_use]
#[derive(Clone, Eq, PartialEq, Hash, Debug, Default)]
pub struct SchemaFile {
    imports: Vec<Import>,
    type_decs: Vec<TypeDec>,
}

impl SchemaFile {
    //! Imports

    /// Gets the imports.
    pub fn imports(&self) -> &[Import] {
        self.imports.as_slice()
    }

    /// Gets the import with the type `name`.
    pub fn import_with_name(&self, name: &str) -> Option<&Import> {
        self.imports
            .iter()
            .find(|import: &&Import| import.type_name() == name)
    }

    /// Adds the `import`.
    pub fn add_import(&mut self, import: Import) -> Result<(), TreeError> {
        self.can_add_import(&import)?;
        self.imports.push(import);
        Ok(())
    }

    /// Takes the imports.
    pub fn take_imports(&mut self) -> Vec<Import> {
        std::mem::take(&mut self.imports)
    }

    /// Checks if the `import` can be added.
    fn can_add_import(&self, import: &Import) -> Result<(), TreeError> {
        if self.import_with_name(&import.type_name()).is_some() {
            return Err(TreeError::DuplicateImportName {
                type_name: import.type_name().into_owned(),
            });
        }
        if self.type_dec_with_name(&import.type_name()).is_some() {
            return Err(TreeError::ImportNameConflict {
                type_name: import.type_name().into_owned(),
            });
        }
        Ok(())
    }
}

impl SchemaFile {
    //! Type Declarations

    /// Gets the type declarations.
    pub fn type_decs(&self) -> &[TypeDec] {
        self.type_decs.as_slice()
    }

    /// Gets the type declaration with the `name`.
    pub fn type_dec_with_name(&self, name: &str) -> Option<&TypeDec> {
        self.type_decs
            .iter()
            .find(|type_dec| type_dec.type_name() == name)
    }

    /// Gets the mutable type tags of the members of the type declarations.
    pub fn type_tags_mut(&mut self) -> impl Iterator<Item = &mut TypeTag> {
        self.type_decs
            .iter_mut()
            .flat_map(|type_dec: &mut TypeDec| type_dec.type_tags_mut())
    }

    /// Adds the `type_dec`.
    pub fn add_type_dec(&mut self, type_dec: TypeDec) -> Result<(), TreeError> {
        self.can_add_type_dec(&type_dec)?;
        self.type_decs.push(type_dec);
        Ok(())
    }

    /// Checks if the `type_dec` can be added.
    fn can_add_type_dec(&self, type_dec: &TypeDec) -> Result<(), TreeError> {
        if self.type_dec_with_name(&type_dec.type_name()).is_some() {
            return Err(TreeError::DuplicateTypeName {
                type_name: type_dec.type_name().into_owned(),
            });
        }
        if self.import_with_name(&type_dec.type_name()).is_some() {
            return Err(TreeError::ImportNameConflict {
                type_name: type_dec.type_name().into_owned(),
            });
        }
        Ok(())
    }
}
