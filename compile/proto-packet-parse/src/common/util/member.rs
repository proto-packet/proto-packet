use crate::{
    Kind, ParseError, ParseErrorReason, TypeDecTree, TypeTagTree, expect, expect_keyword,
    is_keyword_next,
};
use lex::lexer::{Span, Token};
use lex::parser::Parser;

/// Parses the `=` and the tag number of the member with the `member_name`.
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

/// Checks if the `deprecated` keyword is next.
///
/// # Note
/// - Keywords are lexed as names, so `deprecated` is the keyword only when a name follows it.
/// - So a field or a case can be named `deprecated`.
pub(crate) fn is_deprecated_next(p: &Parser<'_, Kind>) -> bool {
    p.check_text(Kind::Ident, TypeDecTree::DEPRECATED_KEYWORD)
        && p.lookahead(1)
            .is_some_and(|next: Token<Kind>| next.kind() == Kind::Ident)
}

/// Parses the `deprecated` keyword in front of a type declaration or a member.
pub(crate) fn parse_deprecated(p: &mut Parser<'_, Kind>) -> Result<Option<Span>, ParseError> {
    if !is_deprecated_next(p) {
        return Ok(None);
    }
    let deprecated: Span = p.peek().span();
    p.advance();
    if is_deprecated_next(p) {
        return Err(ParseError::new(
            p.peek().span(),
            ParseErrorReason::DuplicateDeprecated,
        ));
    }
    Ok(Some(deprecated))
}
