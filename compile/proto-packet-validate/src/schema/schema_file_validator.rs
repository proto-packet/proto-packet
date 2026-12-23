use crate::ValidateError;
use lex::lexer::Span;
use proto_packet_parse::{ImportTree, SchemaFileTree, TypeDecTree};
use proto_packet_tree::{Import, SchemaFile, TreeError, TypeDec};

/// A validator of schema files.
#[must_use]
#[derive(Copy, Clone, Debug)]
pub struct SchemaFileValidator<'a> {
    source: &'a str,
    config_mods: &'a [&'a str],
}

impl<'a> SchemaFileValidator<'a> {
    //! Construction

    /// Creates a new [SchemaFileValidator] for the `source`.
    ///
    /// # Note
    /// - The `config_mods` are the mods of the config names that the generators read.
    pub const fn new(source: &'a str, config_mods: &'a [&'a str]) -> Self {
        Self {
            source,
            config_mods,
        }
    }
}

impl<'a> SchemaFileValidator<'a> {
    //! Properties

    /// Gets the source.
    pub const fn source(&self) -> &'a str {
        self.source
    }

    /// Gets the mods of the config names that the generators read.
    pub const fn config_mods(&self) -> &'a [&'a str] {
        self.config_mods
    }
}

impl SchemaFileValidator<'_> {
    //! Validate

    /// Validates a schema file.
    ///
    /// # Note
    /// - The errors of every import and type declaration are returned.
    /// - A type declaration with errors isn't added, so later ones of its name aren't duplicates.
    pub fn validate(&self, tree: &SchemaFileTree) -> Result<SchemaFile, Vec<ValidateError>> {
        let mut errors: Vec<ValidateError> = Vec::default();
        let mut schema_file: SchemaFile = SchemaFile::default();
        self.add_imports(tree, &mut schema_file, &mut errors);
        self.add_type_decs(tree, &mut schema_file, &mut errors);
        if errors.is_empty() {
            Ok(schema_file)
        } else {
            Err(errors)
        }
    }

    /// Validates the imports of the `tree` and adds them to the `schema_file`.
    fn add_imports(
        &self,
        tree: &SchemaFileTree,
        schema_file: &mut SchemaFile,
        errors: &mut Vec<ValidateError>,
    ) {
        for (index, import_tree) in tree.imports.iter().enumerate() {
            let import: Import = match self.validate_import(import_tree) {
                Ok(import) => import,
                Err(error) => {
                    errors.push(error);
                    continue;
                }
            };
            if let Err(error) = schema_file.add_import(import) {
                errors.push(
                    self.duplicate_error(
                        error,
                        self.import_type_name(import_tree),
                        tree.imports[..index]
                            .iter()
                            .map(|earlier: &ImportTree| self.import_type_name(earlier)),
                    ),
                );
            }
        }
    }

    /// Validates the type declarations of the `tree` and adds them to the `schema_file`.
    fn add_type_decs(
        &self,
        tree: &SchemaFileTree,
        schema_file: &mut SchemaFile,
        errors: &mut Vec<ValidateError>,
    ) {
        for (index, type_dec_tree) in tree.type_decs.iter().enumerate() {
            let type_dec: TypeDec = match self.validate_type_dec(type_dec_tree) {
                Ok(type_dec) => type_dec,
                Err(type_dec_errors) => {
                    errors.extend(type_dec_errors);
                    continue;
                }
            };
            if let Err(error) = schema_file.add_type_dec(type_dec) {
                let earlier: Vec<Span> = match error {
                    TreeError::ImportNameConflict { .. } => tree
                        .imports
                        .iter()
                        .map(|import: &ImportTree| self.import_type_name(import))
                        .collect(),
                    _ => tree.type_decs[..index]
                        .iter()
                        .map(TypeDecTree::type_name)
                        .collect(),
                };
                errors.push(self.duplicate_error(error, type_dec_tree.type_name(), earlier));
            }
        }
    }
}
