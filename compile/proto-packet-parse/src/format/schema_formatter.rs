use crate::format::formatting::Formatting;
use crate::{Kind, ParseError, SchemaFileTree};
use lex::lexer::Token;

/// A formatter of schema files.
///
/// # Note
/// - A file is formatted by its tokens, so every comment stays where it is.
/// - Each import, type declaration, field, case, call & statement is on its own line.
/// - A line is indented by four spaces for each block it is in.
/// - The blank lines of the file are kept, but at most one in a row.
/// - No blank line is at the start or the end of a block.
/// - A blank line is after the imports & between the type declarations.
/// - A blank line is after the config & the reserved statements of a type.
/// - A comment at the end of a line stays at the end of the line.
#[must_use]
#[derive(Copy, Clone, Debug, Default)]
pub struct SchemaFormatter;

impl SchemaFormatter {
    //! Constants

    /// The indent of one level of a block.
    pub const INDENT: &'static str = "    ";
}

impl SchemaFormatter {
    //! Format

    /// Formats the `source` of a schema file.
    ///
    /// # Note
    /// - A formatted file has the same tokens as the `source`, apart from its whitespace.
    /// - A file whose tokens would change is left as it is.
    ///
    /// # Errors
    /// Returns the errors of a file that can't be parsed, which isn't formatted.
    pub fn format(&self, source: &str) -> Result<String, Vec<ParseError>> {
        let _: SchemaFileTree = SchemaFileTree::parse_source(source)?;
        let tokens: Vec<Token<Kind>> = Kind::lexer().lex(source);
        let formatted: String = Formatting::new(source, tokens.as_slice()).format();
        let is_same: bool = self.text_tokens(source) == self.text_tokens(formatted.as_str());
        debug_assert!(is_same, "the formatted file must have the same tokens");

        if is_same {
            Ok(formatted)
        } else {
            Ok(source.to_string())
        }
    }

    /// Gets the kind & the text of each token of the `source` that isn't whitespace.
    fn text_tokens<'a>(&self, source: &'a str) -> Vec<(Kind, &'a str)> {
        Kind::lexer()
            .lex(source)
            .into_iter()
            .filter(|token: &Token<Kind>| token.kind() != Kind::Whitespace)
            .map(|token: Token<Kind>| (token.kind(), token.span().text(source).trim_ascii_end()))
            .collect()
    }
}
