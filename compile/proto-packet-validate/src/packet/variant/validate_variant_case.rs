use crate::{SchemaFileValidator, ValidateError};
use proto_packet_parse::VariantCaseTree;
use proto_packet_tree::{CaseName, TypeTag, VariantCase, WithConfig, WithDeprecated};
use std::num::NonZeroU16;

impl SchemaFileValidator<'_> {
    //! Variant Cases

    /// Validates a variant case.
    pub fn validate_variant_case(
        &self,
        tree: &VariantCaseTree,
    ) -> Result<VariantCase, ValidateError> {
        let case_name: CaseName = self.validate_name(tree.case_name)?;
        let (type_tag, is_boxed): (Option<TypeTag>, bool) = self.validate_case_value(tree)?;
        let tag_number: NonZeroU16 = self.validate_tag_number(tree.tag_number)?;
        let mut case: VariantCase = VariantCase::new(case_name, type_tag, tag_number)
            .with_boxed(is_boxed)
            .with_config(self.validate_config(&tree.config)?)
            .with_deprecated(tree.deprecated.is_some());
        self.add_comments(&mut case, &tree.comments);
        Ok(case)
    }

    /// Validates the type tag and the `box` of the value of a variant case.
    ///
    /// # Note
    /// - A case without a type has no value, so it isn't boxed.
    fn validate_case_value(
        &self,
        tree: &VariantCaseTree,
    ) -> Result<(Option<TypeTag>, bool), ValidateError> {
        let Some(type_tag) = &tree.type_tag else {
            return Ok((None, false));
        };
        let type_tag: TypeTag = self.validate_type_tag(type_tag)?;
        let is_boxed: bool = self.validate_box(tree.boxed, &type_tag)?;
        Ok((Some(type_tag), is_boxed))
    }
}
