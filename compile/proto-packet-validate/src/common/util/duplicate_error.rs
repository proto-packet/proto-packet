use crate::{SchemaFileValidator, ValidateError, ValidateErrorReason};
use lex::lexer::Span;
use proto_packet_tree::TreeError;

impl SchemaFileValidator<'_> {
    //! Duplicates

    /// Creates the error of the tree `error` at the `span`.
    ///
    /// # Note
    /// - The error also points at the first of the `earlier` spans with the same text.
    pub(crate) fn duplicate_error<I>(
        &self,
        error: TreeError,
        span: Span,
        earlier: I,
    ) -> ValidateError
    where
        I: IntoIterator<Item = Span>,
    {
        let text: &str = span.text(self.source());
        let first: Option<Span> = earlier
            .into_iter()
            .find(|earlier: &Span| earlier.text(self.source()) == text);
        ValidateError::new(span, ValidateErrorReason::Tree(error)).with_first(first)
    }
}
