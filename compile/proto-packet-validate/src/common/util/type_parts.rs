use crate::{SchemaFileValidator, ValidateError};
use custom_string::ValidationError;
use lex::lexer::Span;
use proto_packet_parse::{ConfigTree, ReservedTree};
use proto_packet_tree::{Config, TypeName, WithComments, WithConfig, WithDeprecated, WithReserved};

impl SchemaFileValidator<'_> {
    //! Type Parts
    //!
    //! # Note
    //! - The parts of a type that every kind of type declaration shares.
    //! - An error is added to the `errors`, so the errors of every part are returned.

    /// Creates the type with the validated `type_name` and the `new` fn.
    pub(crate) fn validate_new_type<T>(
        &self,
        type_name: Span,
        new: fn(TypeName) -> T,
        errors: &mut Vec<ValidateError>,
    ) -> Option<T> {
        match self.validate_name::<TypeName>(type_name) {
            Ok(type_name) => Some(new(type_name)),
            Err(error) => {
                errors.push(error);
                None
            }
        }
    }

    /// Validates the config of a type.
    pub(crate) fn validate_type_config(
        &self,
        trees: &[ConfigTree],
        errors: &mut Vec<ValidateError>,
    ) -> Config {
        self.validate_config(trees)
            .unwrap_or_else(|error: ValidateError| {
                errors.push(error);
                Config::default()
            })
    }

    /// Validates the reserved statements of the type with the `type_name` and sets them.
    pub(crate) fn validate_type_reserved<N, T>(
        &self,
        element: Option<&mut T>,
        type_name: Span,
        trees: &[ReservedTree],
        errors: &mut Vec<ValidateError>,
    ) where
        for<'a> N: TryFrom<&'a str, Error = ValidationError>,
        T: WithReserved,
    {
        match self.validate_reserved::<N>(trees) {
            Ok(reserved) => {
                if let Some(element) = element
                    && let Err(error) = element.set_reserved(reserved)
                {
                    errors.push(self.set_reserved_error(error, type_name, trees));
                }
            }
            Err(found) => errors.extend(found),
        }
    }

    /// Sets the `config`, the `comments` and the `deprecated` keyword, unless there are `errors`.
    pub(crate) fn finish_type<T>(
        &self,
        element: Option<T>,
        config: Config,
        comments: &[Span],
        deprecated: Option<Span>,
        errors: Vec<ValidateError>,
    ) -> Result<T, Vec<ValidateError>>
    where
        T: WithComments + WithConfig + WithDeprecated,
    {
        match element {
            Some(mut element) if errors.is_empty() => {
                element.set_config(config);
                element.set_deprecated(deprecated.is_some());
                self.add_comments(&mut element, comments);
                Ok(element)
            }
            _ => Err(errors),
        }
    }
}
