use crate::{SchemaFileValidator, ValidateError, ValidateErrorReason, ValidateMember};
use proto_packet_parse::{StructFieldTree, StructTree};
use proto_packet_tree::{Struct, StructField, TreeError, TypeName};

impl ValidateMember for StructFieldTree {
    //! # Note
    //! - A struct can't reserve anything, since its fields are found by their place.

    type TypeDec = Struct;
    type Member = StructField;

    fn new_type_dec(type_name: TypeName) -> Struct {
        Struct::new(type_name)
    }

    fn validate(&self, validator: &SchemaFileValidator<'_>) -> Result<StructField, ValidateError> {
        validator.validate_struct_field(self)
    }

    fn add_member(structure: &mut Struct, field: StructField) -> Result<(), TreeError> {
        structure.add_field(field)
    }

    fn validate_reserved(
        _validator: &SchemaFileValidator<'_>,
        _structure: Option<&mut Struct>,
        tree: &StructTree,
        errors: &mut Vec<ValidateError>,
    ) {
        if let Some(first) = tree.reserved.first() {
            errors.push(ValidateError::new(
                first.keyword,
                ValidateErrorReason::InvalidReserved,
            ));
        }
    }

    fn member_error(
        validator: &SchemaFileValidator<'_>,
        error: TreeError,
        tree: &StructTree,
        index: usize,
    ) -> ValidateError {
        validator.duplicate_error(
            error,
            tree.members[index].field_name,
            tree.members[..index]
                .iter()
                .map(|earlier: &StructFieldTree| earlier.field_name),
        )
    }
}
