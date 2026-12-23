use crate::{SchemaFileValidator, ValidateError};
use lex::lexer::Span;
use proto_packet_parse::ReservedTree;
use proto_packet_tree::TreeError;

impl SchemaFileValidator<'_> {
    //! Tagged Members

    /// Creates the error of the tree `error` of a member with a tag number.
    ///
    /// # Note
    /// - An error of a tag number is at the `tag_number`, and any other error at the `name`.
    /// - The error also points at the `earlier` member or the `reserved` item it conflicts with.
    pub(crate) fn tagged_member_error<I>(
        &self,
        error: TreeError,
        name: Span,
        tag_number: Span,
        earlier: I,
        reserved: &[ReservedTree],
    ) -> ValidateError
    where
        I: Iterator<Item = (Span, Span)>,
    {
        match error {
            TreeError::ReservedTagNumber { .. } => self.reserved_error(error, tag_number, reserved),
            TreeError::ReservedName { .. } => self.reserved_error(error, name, reserved),
            TreeError::DuplicateTagNumber { .. } => self.duplicate_error(
                error,
                tag_number,
                earlier.map(|(_, tag_number): (Span, Span)| tag_number),
            ),
            _ => self.duplicate_error(error, name, earlier.map(|(name, _): (Span, Span)| name)),
        }
    }
}
