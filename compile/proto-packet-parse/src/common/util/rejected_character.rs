use crate::{ParseError, ParseErrorReason};
use lex::lexer::Span;

/// Checks if a schema file can't have the character `c`, not even in a comment.
///
/// # Note
/// - The docs of the generated code have the comments, and some compilers reject `c` in them.
/// - A `\r` is only allowed in the `\r\n` at the end of a line, which the caller checks.
pub(crate) const fn is_rejected(c: char) -> bool {
    match c {
        '\t' | '\n' => false,
        // The line separators, and the characters that change the direction of the text
        '\u{2028}'..='\u{202E}' | '\u{2066}'..='\u{2069}' => true,
        // The byte order mark, and two characters that no text has
        '\u{FEFF}' | '\u{FFFE}' | '\u{FFFF}' => true,
        c => c.is_control(),
    }
}

/// Finds the first character of the `source` that a schema file can't have, as its error.
pub(crate) fn find_rejected_character(source: &str) -> Option<ParseError> {
    let (offset, c): (usize, char) =
        source.char_indices().find(|(offset, c): &(usize, char)| {
            is_rejected(*c) && !source[*offset..].starts_with("\r\n")
        })?;
    let span: Span = Span::new(offset as u32, c.len_utf8() as u32);
    Some(ParseError::new(
        span,
        ParseErrorReason::UnrecognizedCharacter,
    ))
}
