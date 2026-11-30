use crate::{SchemaFileValidator, ValidateError};
use custom_string::ValidationError;
use lex::lexer::Span;
use proto_packet_parse::ImportTree;
use proto_packet_tree::{Import, QualifiedName, TypeName, WithTypeName};

impl SchemaFileValidator<'_> {
    //! Imports

    /// Validates an import.
    ///
    /// # Note
    /// - An import names a type in another schema file, so its name has a mod path.
    pub fn validate_import(&self, tree: &ImportTree) -> Result<Import, ValidateError> {
        let span: Span = tree.name.span();
        let name: QualifiedName = QualifiedName::new(tree.name.to_text(self.source()))
            .map_err(|error: ValidationError| ValidateError::invalid_name(span, error.message()))?;
        let Some(mod_path) = name.mod_path() else {
            return Err(ValidateError::invalid_name(
                span,
                "imports must have a mod path",
            ));
        };
        let import: Import = Import::new(mod_path, name.type_name());
        match tree.alias {
            Some(alias) => Ok(import.with_alias(self.validate_name::<TypeName>(alias)?)),
            None => Ok(import),
        }
    }

    /// Gets the span of the type name of an import: its alias, or its last name without an alias.
    pub(crate) fn import_type_name(&self, tree: &ImportTree) -> Span {
        tree.alias.unwrap_or_else(|| {
            tree.name
                .idents()
                .last()
                .copied()
                .unwrap_or_else(|| tree.name.span())
        })
    }
}
