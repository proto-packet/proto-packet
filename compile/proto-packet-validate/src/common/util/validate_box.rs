use crate::{SchemaFileValidator, ValidateError, ValidateErrorReason};
use lex::lexer::Span;
use proto_packet_tree::TypeTag;

impl SchemaFileValidator<'_> {
    //! Boxes

    /// Validates the `boxed` keyword of a field or a case of the `type_tag`.
    ///
    /// # Note
    /// - Returns if the field or the case is boxed.
    /// - Only a named type or an array can be boxed, as can an option of one.
    pub(crate) fn validate_box(
        &self,
        boxed: Option<Span>,
        type_tag: &TypeTag,
    ) -> Result<bool, ValidateError> {
        let base: &TypeTag = match type_tag {
            TypeTag::Option { base } => base,
            _ => type_tag,
        };
        match boxed {
            Some(boxed) if !matches!(base, TypeTag::Named(_) | TypeTag::Array { .. }) => {
                Err(ValidateError::new(boxed, ValidateErrorReason::InvalidBox))
            }
            boxed => Ok(boxed.is_some()),
        }
    }
}
