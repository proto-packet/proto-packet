use crate::{Kind, ParseError, ParseErrorReason, expect, expected, is_keyword_next};
use lex::lexer::Span;
use lex::parser::Parser;

/// A parsed item of a reserved statement.
#[must_use]
#[derive(Copy, Clone, Eq, PartialEq, Debug)]
pub enum ReservedItemTree {
    /// A tag number. (ex: `4`)
    Tag(Span),

    /// The tag numbers from the `start` to the `end`, with both. (ex: `7 to 9`)
    Range {
        /// The first tag number.
        start: Span,

        /// The last tag number.
        end: Span,
    },

    /// A name. (ex: `size`)
    Name(Span),
}

impl ReservedItemTree {
    //! Constants

    /// The keyword between the start and the end of a range.
    pub const TO_KEYWORD: &'static str = "to";
}

impl ReservedItemTree {
    //! Properties

    /// Gets the span from the start of the item to its end.
    pub fn span(&self) -> Span {
        match self {
            Self::Tag(span) | Self::Name(span) => *span,
            Self::Range { start, end } => start.combine(*end),
        }
    }
}

impl ReservedItemTree {
    //! Parse

    /// Parses an item of a reserved statement.
    pub fn parse(p: &mut Parser<'_, Kind>) -> Result<Self, ParseError> {
        if let Some(name) = p.accept(Kind::Ident) {
            return Ok(Self::Name(name.span()));
        }
        let Some(start) = p.accept(Kind::Digits) else {
            return Err(expected(p, ParseErrorReason::ExpectedReservedItem));
        };
        if !is_keyword_next(p, Self::TO_KEYWORD) {
            return Ok(Self::Tag(start.span()));
        }
        p.accept(Kind::Ident);
        let end: Span = expect(p, Kind::Digits, ParseErrorReason::ExpectedTagNumber)?;
        Ok(Self::Range {
            start: start.span(),
            end,
        })
    }
}
