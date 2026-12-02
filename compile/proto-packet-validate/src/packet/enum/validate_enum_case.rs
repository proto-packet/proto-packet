use crate::{SchemaFileValidator, ValidateError};
use proto_packet_parse::EnumCaseTree;
use proto_packet_tree::{CaseName, EnumCase, WithConfig, WithDeprecated};
use std::num::NonZeroU16;

impl SchemaFileValidator<'_> {
    //! Enum Cases

    /// Validates an enum case.
    pub fn validate_enum_case(&self, tree: &EnumCaseTree) -> Result<EnumCase, ValidateError> {
        let case_name: CaseName = self.validate_name(tree.case_name)?;
        let tag_number: NonZeroU16 = self.validate_tag_number(tree.tag_number)?;
        let mut case: EnumCase = EnumCase::new(case_name, tag_number)
            .with_config(self.validate_config(&tree.config)?)
            .with_deprecated(tree.deprecated.is_some());
        self.add_comments(&mut case, &tree.comments);
        Ok(case)
    }
}
