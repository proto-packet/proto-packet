use crate::{SchemaFileValidator, ValidateError, ValidateErrorReason};
use proto_packet_parse::{StructFieldTree, StructTree};
use proto_packet_tree::{Config, Struct, StructField};

impl SchemaFileValidator<'_> {
    //! Structs

    /// Validates a struct.
    ///
    /// # Note
    /// - The errors of every part & every field are returned.
    pub fn validate_struct(&self, tree: &StructTree) -> Result<Struct, Vec<ValidateError>> {
        let mut errors: Vec<ValidateError> = Vec::default();
        let mut structure: Option<Struct> =
            self.validate_new_type(tree.type_name, Struct::new, &mut errors);
        let config: Config = self.validate_type_config(&tree.config, &mut errors);
        if let Some(first) = tree.reserved.first() {
            let reason: &str =
                "a struct can't reserve anything, since its fields are found by their place";
            errors.push(ValidateError::new(
                first.keyword,
                ValidateErrorReason::InvalidReserved { reason },
            ));
        }
        self.add_struct_fields(tree, structure.as_mut(), &mut errors);
        self.finish_type(structure, config, &tree.comments, errors)
    }

    /// Validates the fields of the struct `tree` & adds them to the `structure`.
    fn add_struct_fields(
        &self,
        tree: &StructTree,
        mut structure: Option<&mut Struct>,
        errors: &mut Vec<ValidateError>,
    ) {
        for (index, field_tree) in tree.fields.iter().enumerate() {
            let field: StructField = match self.validate_struct_field(field_tree) {
                Ok(field) => field,
                Err(error) => {
                    errors.push(error);
                    continue;
                }
            };
            if let Some(structure) = structure.as_deref_mut()
                && let Err(error) = structure.add_field(field)
            {
                errors.push(
                    self.duplicate_error(
                        error,
                        field_tree.field_name,
                        tree.fields[..index]
                            .iter()
                            .map(|earlier: &StructFieldTree| earlier.field_name),
                    ),
                );
            }
        }
    }
}
