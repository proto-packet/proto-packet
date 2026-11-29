use crate::{
    Kind, ParseError, ParseErrorReason, TypeTagTree, expect, expect_keyword, is_keyword_next,
};
use lex::lexer::Span;
use lex::parser::Parser;

/// Parses the `=` & the tag number of the member with the `member_name`.
///
/// # Note
/// - A missing tag number gets its own error, clearer than expecting a `=`.
pub(crate) fn parse_tag_number(
    p: &mut Parser<'_, Kind>,
    member_name: Span,
    missing: ParseErrorReason,
) -> Result<Span, ParseError> {
    if p.check(Kind::Semi) || p.check(Kind::LBrace) {
        return Err(ParseError::new(member_name, missing));
    }
    expect(p, Kind::Equals, ParseErrorReason::ExpectedEquals)?;
    expect(p, Kind::Digits, ParseErrorReason::ExpectedTagNumber)
}

/// Parses the `box` keyword in front of the type of a field or a case.
pub(crate) fn parse_box(p: &mut Parser<'_, Kind>) -> Result<Option<Span>, ParseError> {
    if !is_keyword_next(p, TypeTagTree::BOX_KEYWORD) {
        return Ok(None);
    }
    let boxed: Span = expect_keyword(
        p,
        TypeTagTree::BOX_KEYWORD,
        ParseErrorReason::ExpectedTypeTag,
    )?;
    if is_keyword_next(p, TypeTagTree::BOX_KEYWORD) {
        return Err(ParseError::new(
            p.peek().span(),
            ParseErrorReason::DuplicateBox,
        ));
    }
    Ok(Some(boxed))
}
