use crate::{
    ImportTree, Kind, ParseError, ParseErrorReason, TypeDecTree, expect, expected, is_keyword_next,
};
use lex::lexer::Span;
use lex::parser::Parser;

/// A parsed name, with or without a mod path. (ex: `the.mod.path.TypeName`)
///
/// # Contract
/// - There is at least one identifier.
/// - The span is from the first identifier to the last.
#[must_use]
#[derive(Clone, Eq, PartialEq, Debug)]
pub struct NameTree {
    idents: Vec<Span>,
    span: Span,
}

impl NameTree {
    //! Properties

    /// Gets the identifiers between the dots.
    pub fn idents(&self) -> &[Span] {
        self.idents.as_slice()
    }

    /// Gets the last identifier. (ex: `TypeName` in `the.mod.path.TypeName`)
    pub fn last_ident(&self) -> Span {
        self.idents.last().copied().unwrap_or(self.span)
    }

    /// Gets the span from the first identifier to the last.
    pub const fn span(&self) -> Span {
        self.span
    }
}

impl NameTree {
    //! Conversions

    /// Converts the name to its text in the `source`.
    #[must_use]
    pub fn to_text(&self, source: &str) -> String {
        let idents: Vec<&str> = self
            .idents
            .iter()
            .map(|ident: &Span| ident.text(source))
            .collect();
        idents.join(".")
    }
}

impl NameTree {
    //! Parse

    /// Parses a name, or fails with the `reason` if there is no first identifier.
    pub fn parse(p: &mut Parser<'_, Kind>, reason: ParseErrorReason) -> Result<Self, ParseError> {
        let first: Span = Self::parse_ident(p, reason)?;
        let mut idents: Vec<Span> = vec![first];
        let mut span: Span = first;
        while p.accept(Kind::Dot).is_some() {
            let ident: Span = Self::parse_ident(p, ParseErrorReason::ExpectedName)?;
            idents.push(ident);
            span = span.combine(ident);
        }
        Ok(Self { idents, span })
    }

    /// Parses an identifier of a name, or fails with the `reason`.
    ///
    /// # Note
    /// - The keyword of an import or a type declaration starts the next statement, not a name.
    fn parse_ident(p: &mut Parser<'_, Kind>, reason: ParseErrorReason) -> Result<Span, ParseError> {
        let is_statement_next: bool = is_keyword_next(p, ImportTree::KEYWORD)
            || TypeDecTree::KEYWORDS
                .iter()
                .any(|keyword: &&str| is_keyword_next(p, keyword));
        if is_statement_next {
            return Err(expected(p, reason));
        }
        expect(p, Kind::Ident, reason)
    }
}
