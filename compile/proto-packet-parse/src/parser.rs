use crate::Kind;
use lex::parser::Parser;

/// Creates a parser that skips whitespace and comments.
///
/// # Note
/// - The comments directly above a token are its leading comments.
pub fn parser(source: &str) -> Parser<'_, Kind> {
    Parser::new(source, Kind::lexer().lex(source))
        .with_skip(Kind::Whitespace)
        .with_skip(Kind::LineComment)
        .with_line_comment(Kind::LineComment, "//")
}
