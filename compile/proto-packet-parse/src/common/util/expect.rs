use crate::{Kind, ParseError, ParseErrorReason};
use lex::lexer::{Span, Token};
use lex::parser::Parser;

/// Takes a token of the `kind`, or fails with the `reason`.
pub(crate) fn expect(
    p: &mut Parser<'_, Kind>,
    kind: Kind,
    reason: ParseErrorReason,
) -> Result<Span, ParseError> {
    match p.accept(kind) {
        Some(token) => Ok(token.span()),
        None => Err(expected(p, reason)),
    }
}

/// Takes the `keyword`, or fails with the `reason`.
///
/// # Note
/// - Keywords are lexed as names. A field can be named `struct`.
pub(crate) fn expect_keyword(
    p: &mut Parser<'_, Kind>,
    keyword: &str,
    reason: ParseErrorReason,
) -> Result<Span, ParseError> {
    match p.accept_text(Kind::Ident, keyword) {
        Some(token) => Ok(token.span()),
        None => Err(expected(p, reason)),
    }
}

/// Checks if the `keyword` is next.
///
/// # Note
/// - Keywords are lexed as names.
/// - A keyword followed by a `.` is the first name of a mod path.
pub(crate) fn is_keyword_next(p: &Parser<'_, Kind>, keyword: &str) -> bool {
    p.check_text(Kind::Ident, keyword)
        && !p
            .lookahead(1)
            .is_some_and(|next: Token<Kind>| next.kind() == Kind::Dot)
}

/// Creates the error of the `reason` at the unexpected token the parser is on.
///
/// # Note
/// - An unrecognized character is the error, whatever was expected.
/// - A found token on a later line, or the end of the file, moves the error to the token before.
/// - The error of an expected import, type declaration or member stays at the found token.
pub(crate) fn expected(p: &Parser<'_, Kind>, reason: ParseErrorReason) -> ParseError {
    let found: Token<Kind> = p.peek();
    if found.kind() == Kind::Unrecognized {
        return ParseError::new(found.span(), ParseErrorReason::UnrecognizedCharacter);
    }
    let span: Span = match previous(p) {
        Some(previous) if !reason.is_item_start() && is_far(p, previous, found) => previous.span(),
        _ => found.span(),
    };
    ParseError::new(span, reason).with_found(found)
}

/// Gets the token before the one the parser is on, skipping whitespace and comments.
fn previous(p: &Parser<'_, Kind>) -> Option<Token<Kind>> {
    p.tokens()[..p.pos()]
        .iter()
        .rev()
        .find(|token: &&Token<Kind>| !matches!(token.kind(), Kind::Whitespace | Kind::LineComment))
        .copied()
}

/// Checks if the `found` token is the end of the file, or on a later line than the `previous`.
fn is_far(p: &Parser<'_, Kind>, previous: Token<Kind>, found: Token<Kind>) -> bool {
    let between: &str = &p.source()[previous.span().end() as usize..found.span().offset() as usize];
    found.kind() == Kind::EndOfFile || between.contains('\n')
}
