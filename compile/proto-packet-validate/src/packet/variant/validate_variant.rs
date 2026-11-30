use crate::{SchemaFileValidator, ValidateError};
use proto_packet_parse::{VariantCaseTree, VariantTree};
use proto_packet_tree::{CaseName, Config, Variant, VariantCase};

impl SchemaFileValidator<'_> {
    //! Variants

    /// Validates a variant.
    ///
    /// # Note
    /// - The errors of every part & every case are returned.
    pub fn validate_variant(&self, tree: &VariantTree) -> Result<Variant, Vec<ValidateError>> {
        let mut errors: Vec<ValidateError> = Vec::default();
        let mut variant: Option<Variant> =
            self.validate_new_type(tree.type_name, Variant::new, &mut errors);
        let config: Config = self.validate_type_config(&tree.config, &mut errors);
        self.validate_type_reserved::<CaseName, Variant>(
            variant.as_mut(),
            tree.type_name,
            &tree.reserved,
            &mut errors,
        );
        self.add_variant_cases(tree, variant.as_mut(), &mut errors);
        self.finish_type(variant, config, &tree.comments, errors)
    }

    /// Validates the cases of the variant `tree` & adds them to the `variant`.
    fn add_variant_cases(
        &self,
        tree: &VariantTree,
        mut variant: Option<&mut Variant>,
        errors: &mut Vec<ValidateError>,
    ) {
        for (index, case_tree) in tree.members.iter().enumerate() {
            let case: VariantCase = match self.validate_variant_case(case_tree) {
                Ok(case) => case,
                Err(error) => {
                    errors.push(error);
                    continue;
                }
            };
            if let Some(variant) = variant.as_deref_mut()
                && let Err(error) = variant.add_case(case)
            {
                errors.push(
                    self.tagged_member_error(
                        error,
                        case_tree.case_name,
                        case_tree.tag_number,
                        tree.members[..index]
                            .iter()
                            .map(|earlier: &VariantCaseTree| {
                                (earlier.case_name, earlier.tag_number)
                            }),
                        &tree.reserved,
                    ),
                );
            }
        }
    }
}
