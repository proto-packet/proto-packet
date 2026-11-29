use crate::{ConfigTree, Kind, ParseError, ParseErrorReason, expect, parse_tag_number};
use lex::lexer::Span;
use lex::parser::Parser;

/// A parsed enum case.
#[must_use]
#[derive(Clone, Eq, PartialEq, Debug)]
pub struct EnumCaseTree {
    /// The comments above the case.
    pub comments: Vec<Span>,

    /// The name of the case.
    pub case_name: Span,

    /// The tag number.
    pub tag_number: Span,

    /// The config.
    pub config: Vec<ConfigTree>,
}

impl EnumCaseTree {
    //! Parse

    /// Parses an enum case.
    ///
    /// # Note
    /// - A type gets its own error, clearer than expecting a `=`.
    pub fn parse(p: &mut Parser<'_, Kind>) -> Result<Self, ParseError> {
        let comments: Vec<Span> = p.leading_comments();
        let case_name: Span = expect(p, Kind::Ident, ParseErrorReason::ExpectedCaseName)?;
        if p.check(Kind::Colon) {
            return Err(ParseError::new(
                p.peek().span(),
                ParseErrorReason::UnexpectedCaseType,
            ));
        }
        let tag_number: Span =
            parse_tag_number(p, case_name, ParseErrorReason::MissingCaseTagNumber)?;
        let config: Vec<ConfigTree> = ConfigTree::parse_block(p)?;
        expect(p, Kind::Semi, ParseErrorReason::ExpectedSemicolon)?;
        Ok(Self {
            comments,
            case_name,
            tag_number,
            config,
        })
    }
}
