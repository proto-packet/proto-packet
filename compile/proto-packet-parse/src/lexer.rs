use lex::lexer::matchers::{digits, ident, whitespace};
use lex::{lexer, line_comment, literal};

lexer! {
    /// A kind of token.
    #[must_use]
    #[derive(Copy, Clone, Eq, PartialEq, Hash, Debug)]
    pub enum Kind {
        LineComment: line_comment!("//"),
        Whitespace: whitespace,
        Ident: ident,
        Digits: digits,
        String: string,
        LBrace: literal!("{"),
        RBrace: literal!("}"),
        LBracket: literal!("["),
        RBracket: literal!("]"),
        LAngle: literal!("<"),
        RAngle: literal!(">"),
        Comma: literal!(","),
        Colon: literal!(":"),
        Equals: literal!("="),
        Dot: literal!("."),
        Semi: literal!(";"),
    }
}

/// Matches a string in double quotes, where a `\\` escapes the next character.
///
/// # Note
/// - A string ends on its line, so a string without its end quote isn't a token.
/// - A `\\` can't escape the end of the line.
fn string(source: &str) -> Option<usize> {
    let bytes: &[u8] = source.as_bytes();
    if bytes.first() != Some(&b'"') {
        return None;
    }
    let mut index: usize = 1;
    while let Some(byte) = bytes.get(index) {
        match byte {
            b'"' => return Some(index + 1),
            b'\n' => return None,
            b'\\' if bytes.get(index + 1) == Some(&b'\n') => return None,
            b'\\' => index += 2,
            _ => index += 1,
        }
    }
    None
}
