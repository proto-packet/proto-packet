use crate::{Kind, ParseError, ParseErrorReason, ReservedItemTree, expect, expect_keyword};
use lex::lexer::{Span, Token};
use lex::parser::Parser;

/// A parsed reserved statement. (ex: `reserved 4, 7 to 9, size;`)
#[must_use]
#[derive(Clone, Eq, PartialEq, Debug)]
pub struct ReservedTree {
    /// The `reserved` keyword.
    pub keyword: Span,

    /// The items.
    pub items: Vec<ReservedItemTree>,
}

impl ReservedTree {
    //! Constants

    /// The keyword that starts a reserved statement.
    pub const KEYWORD: &'static str = "reserved";
}

impl ReservedTree {
    //! Parse

    /// Checks if a reserved statement is next.
    ///
    /// # Note
    /// - Keywords are lexed as names, so `reserved` is the keyword only when an item follows it.
    #[must_use]
    pub fn is_next(p: &Parser<'_, Kind>) -> bool {
        p.check_text(Kind::Ident, Self::KEYWORD)
            && p.lookahead(1)
                .is_some_and(|next: Token<Kind>| matches!(next.kind(), Kind::Digits | Kind::Ident))
    }

    /// Parses a reserved statement.
    pub fn parse(p: &mut Parser<'_, Kind>) -> Result<Self, ParseError> {
        let keyword: Span =
            expect_keyword(p, Self::KEYWORD, ParseErrorReason::ExpectedReservedItem)?;
        let mut items: Vec<ReservedItemTree> = vec![ReservedItemTree::parse(p)?];
        while p.accept(Kind::Comma).is_some() {
            items.push(ReservedItemTree::parse(p)?);
        }
        expect(p, Kind::Semi, ParseErrorReason::ExpectedSemicolon)?;
        Ok(Self { keyword, items })
    }

    /// Fails if a reserved statement is next.
    pub fn expect_none(p: &Parser<'_, Kind>) -> Result<(), ParseError> {
        if Self::is_next(p) {
            Err(ParseError::new(
                p.peek().span(),
                ParseErrorReason::MisplacedReserved,
            ))
        } else {
            Ok(())
        }
    }
}
