use crate::{Kind, ParseError, ParseErrorReason, expected};
use lex::lexer::Span;
use lex::parser::Parser;

/// A parsed config value.
#[must_use]
#[derive(Copy, Clone, Eq, PartialEq, Debug)]
pub enum ConfigValueTree {
    /// A word. (ex: `true`)
    Word(Span),

    /// A string in double quotes, with its quotes. (ex: `"Vec3"`)
    String(Span),
}

impl ConfigValueTree {
    //! Properties

    /// Gets the span.
    pub const fn span(&self) -> Span {
        match self {
            Self::Word(span) | Self::String(span) => *span,
        }
    }
}

impl ConfigValueTree {
    //! Parse

    /// Parses a config value.
    pub fn parse(p: &mut Parser<'_, Kind>) -> Result<Self, ParseError> {
        if let Some(word) = p.accept(Kind::Ident) {
            Ok(Self::Word(word.span()))
        } else if let Some(string) = p.accept(Kind::String) {
            Ok(Self::String(string.span()))
        } else {
            Err(expected(p, ParseErrorReason::ExpectedConfigValue))
        }
    }
}
