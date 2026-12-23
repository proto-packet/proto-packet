use crate::{SchemaFileValidator, ValidateError, ValidateErrorReason};
use lex::lexer::Span;
use std::num::NonZeroU16;
use std::str::FromStr;

impl SchemaFileValidator<'_> {
    //! Numbers

    /// Validates the number at the `span`, or fails with the `reason`.
    ///
    /// # Note
    /// - A number is only its digits, with no sign and no leading zero.
    pub(crate) fn validate_number<N>(
        &self,
        span: Span,
        reason: ValidateErrorReason,
    ) -> Result<N, ValidateError>
    where
        N: FromStr,
    {
        let text: &str = span.text(self.source());
        let is_plain: bool = text.starts_with(|first: char| ('1'..='9').contains(&first));
        match text.parse::<N>() {
            Ok(number) if is_plain => Ok(number),
            _ => Err(ValidateError::new(span, reason)),
        }
    }

    /// Validates the tag number at the `span`.
    pub(crate) fn validate_tag_number(&self, span: Span) -> Result<NonZeroU16, ValidateError> {
        self.validate_number(span, ValidateErrorReason::InvalidTagNumber)
    }
}
