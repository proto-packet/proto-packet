use crate::{SchemaFileValidator, ValidateError};
use proto_packet_parse::{EnumCaseTree, EnumTree};
use proto_packet_tree::{CaseName, Config, Enum, EnumCase};

impl SchemaFileValidator<'_> {
    //! Enums

    /// Validates an enum.
    ///
    /// # Note
    /// - The errors of every part & every case are returned.
    pub fn validate_enum(&self, tree: &EnumTree) -> Result<Enum, Vec<ValidateError>> {
        let mut errors: Vec<ValidateError> = Vec::default();
        let mut enumeration: Option<Enum> =
            self.validate_new_type(tree.type_name, Enum::new, &mut errors);
        let config: Config = self.validate_type_config(&tree.config, &mut errors);
        self.validate_type_reserved::<CaseName, Enum>(
            enumeration.as_mut(),
            tree.type_name,
            &tree.reserved,
            &mut errors,
        );
        self.add_enum_cases(tree, enumeration.as_mut(), &mut errors);
        self.finish_type(enumeration, config, &tree.comments, errors)
    }

    /// Validates the cases of the enum `tree` & adds them to the `enumeration`.
    fn add_enum_cases(
        &self,
        tree: &EnumTree,
        mut enumeration: Option<&mut Enum>,
        errors: &mut Vec<ValidateError>,
    ) {
        for (index, case_tree) in tree.members.iter().enumerate() {
            let case: EnumCase = match self.validate_enum_case(case_tree) {
                Ok(case) => case,
                Err(error) => {
                    errors.push(error);
                    continue;
                }
            };
            if let Some(enumeration) = enumeration.as_deref_mut()
                && let Err(error) = enumeration.add_case(case)
            {
                errors.push(
                    self.tagged_member_error(
                        error,
                        case_tree.case_name,
                        case_tree.tag_number,
                        tree.members[..index]
                            .iter()
                            .map(|earlier: &EnumCaseTree| (earlier.case_name, earlier.tag_number)),
                        &tree.reserved,
                    ),
                );
            }
        }
    }
}
