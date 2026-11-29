use crate::{SchemaFileValidator, ValidateError};
use custom_string::ValidationError;
use lex::lexer::Span;

impl SchemaFileValidator<'_> {
    //! Names

    /// Validates a name against the rules of its kind.
    pub(crate) fn validate_name<N>(&self, span: Span) -> Result<N, ValidateError>
    where
        for<'a> N: TryFrom<&'a str, Error = ValidationError>,
    {
        match N::try_from(span.text(self.source())) {
            Ok(name) => Ok(name),
            Err(error) => Err(ValidateError::invalid_name(span, error.message())),
        }
    }
}
