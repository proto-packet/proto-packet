use crate::{SchemaFileValidator, ValidateError, ValidateMember};
use proto_packet_parse::{EnumCaseTree, EnumTree};
use proto_packet_tree::{CaseName, Enum, EnumCase, TreeError, TypeName};

impl ValidateMember for EnumCaseTree {
    type TypeDec = Enum;
    type Member = EnumCase;

    fn new_type_dec(type_name: TypeName) -> Enum {
        Enum::new(type_name)
    }

    fn validate(&self, validator: &SchemaFileValidator<'_>) -> Result<EnumCase, ValidateError> {
        validator.validate_enum_case(self)
    }

    fn add_member(enumeration: &mut Enum, case: EnumCase) -> Result<(), TreeError> {
        enumeration.add_case(case)
    }

    fn validate_reserved(
        validator: &SchemaFileValidator<'_>,
        enumeration: Option<&mut Enum>,
        tree: &EnumTree,
        errors: &mut Vec<ValidateError>,
    ) {
        validator.validate_type_reserved::<CaseName, Enum>(
            enumeration,
            tree.type_name,
            &tree.reserved,
            errors,
        );
    }

    fn member_error(
        validator: &SchemaFileValidator<'_>,
        error: TreeError,
        tree: &EnumTree,
        index: usize,
    ) -> ValidateError {
        let case: &EnumCaseTree = &tree.members[index];
        validator.tagged_member_error(
            error,
            case.case_name,
            case.tag_number,
            tree.members[..index]
                .iter()
                .map(|earlier: &EnumCaseTree| (earlier.case_name, earlier.tag_number)),
            &tree.reserved,
        )
    }
}
