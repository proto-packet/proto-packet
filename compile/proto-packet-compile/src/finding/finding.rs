use lex::lexer::Span;
use std::fmt::Display;

/// A finding in a schema file that isn't an error of the file. (ex: a warning)
pub trait Finding: Display {
    /// Gets the code.
    fn code(&self) -> &'static str;

    /// Finds the span of the finding in the `source` of its schema file.
    ///
    /// # Note
    /// - The trees have no spans, so the span is found in the parsed source.
    fn span_in(&self, source: &str) -> Option<Span>;
}
