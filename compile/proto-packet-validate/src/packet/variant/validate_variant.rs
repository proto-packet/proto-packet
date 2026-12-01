use crate::{SchemaFileValidator, ValidateError, ValidateMember};
use proto_packet_parse::{VariantCaseTree, VariantTree};
use proto_packet_tree::{CaseName, TreeError, TypeName, Variant, VariantCase};

impl ValidateMember for VariantCaseTree {
    type TypeDec = Variant;
    type Member = VariantCase;

    fn new_type_dec(type_name: TypeName) -> Variant {
        Variant::new(type_name)
    }

    fn validate(&self, validator: &SchemaFileValidator<'_>) -> Result<VariantCase, ValidateError> {
        validator.validate_variant_case(self)
    }

    fn add_member(variant: &mut Variant, case: VariantCase) -> Result<(), TreeError> {
        variant.add_case(case)
    }

    fn validate_reserved(
        validator: &SchemaFileValidator<'_>,
        variant: Option<&mut Variant>,
        tree: &VariantTree,
        errors: &mut Vec<ValidateError>,
    ) {
        validator.validate_type_reserved::<CaseName, Variant>(
            variant,
            tree.type_name,
            &tree.reserved,
            errors,
        );
    }

    fn member_error(
        validator: &SchemaFileValidator<'_>,
        error: TreeError,
        tree: &VariantTree,
        index: usize,
    ) -> ValidateError {
        let case: &VariantCaseTree = &tree.members[index];
        validator.tagged_member_error(
            error,
            case.case_name,
            case.tag_number,
            tree.members[..index]
                .iter()
                .map(|earlier: &VariantCaseTree| (earlier.case_name, earlier.tag_number)),
            &tree.reserved,
        )
    }
}
