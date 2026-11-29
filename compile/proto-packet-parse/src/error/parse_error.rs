use crate::{Kind, ParseErrorReason, span_report};
use clerr::Report;
use lex::lexer::{Span, Token};
use std::fmt::{Display, Formatter};

/// An error parsing a schema file.
#[must_use]
#[derive(Copy, Clone, Eq, PartialEq, Hash, Debug)]
pub struct ParseError {
    span: Span,
    reason: ParseErrorReason,
    found: Option<Token<Kind>>,
}

impl ParseError {
    //! Construction

    /// Creates a new [ParseError].
    pub const fn new(span: Span, reason: ParseErrorReason) -> Self {
        Self {
            span,
            reason,
            found: None,
        }
    }

    /// Sets the token `found` instead of the expected one. Returns the error itself.
    pub const fn with_found(mut self, found: Token<Kind>) -> Self {
        self.found = Some(found);
        self
    }
}

impl ParseError {
    //! Properties

    /// Gets the source span.
    pub const fn span(self) -> Span {
        self.span
    }

    /// Gets the reason.
    pub const fn reason(self) -> ParseErrorReason {
        self.reason
    }
}

impl ParseError {
    //! Report

    /// Gets the message, with the text of the `source` that was found.
    ///
    /// # Panics
    /// Panics if the `span` is not valid in the `source`.
    pub fn message(self, source: &str) -> String {
        match self.found {
            None if self.reason == ParseErrorReason::UnrecognizedCharacter => {
                format!("{} `{}`", self.reason.message(), self.span.text(source))
            }
            None => self.reason.message().to_string(),
            Some(found) if found.kind() == Kind::EndOfFile => {
                format!("{}, found the end of the file", self.reason.message())
            }
            Some(found) => format!(
                "{}, found `{}`",
                self.reason.message(),
                found.span().text(source)
            ),
        }
    }

    /// Creates the report of the error.
    ///
    /// # Note
    /// - An error that points at the token before the one found says so under the token.
    ///
    /// # Panics
    /// Panics if the `span` is not valid in the `source`.
    pub fn report(self, file_name: &str, source: &str) -> Report {
        let label: &str = match self.found {
            Some(found) if found.span() != self.span => "expected after this",
            _ => "",
        };
        span_report(
            self.span,
            self.reason.code(),
            self.message(source).as_str(),
            label,
            file_name,
            source,
        )
    }
}

impl std::error::Error for ParseError {}

impl Display for ParseError {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.reason.message())
    }
}
