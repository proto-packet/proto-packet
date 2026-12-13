use crate::{Kind, NameTree, ParseError, ParseErrorReason, expect, expect_keyword};
use lex::lexer::Span;
use lex::parser::Parser;

/// A parsed import. (ex: `import the.mod.path.TypeName as Alias;`)
#[must_use]
#[derive(Clone, Eq, PartialEq, Debug)]
pub struct ImportTree {
    /// The span of the import.
    pub span: Span,

    /// The name of the imported type.
    pub name: NameTree,

    /// The alias.
    pub alias: Option<Span>,
}

impl ImportTree {
    //! Constants

    /// The keyword that starts an import.
    pub const KEYWORD: &'static str = "import";

    /// The keyword in front of the alias.
    pub const AS_KEYWORD: &'static str = "as";
}

impl ImportTree {
    //! Parse

    /// Parses an import.
    ///
    /// # Note
    /// - The `as` is a keyword only after the name, so a mod or a type can be named `as`.
    pub fn parse(p: &mut Parser<'_, Kind>) -> Result<Self, ParseError> {
        let start: Span = expect_keyword(p, Self::KEYWORD, ParseErrorReason::ExpectedImport)?;
        let name: NameTree = NameTree::parse(p, ParseErrorReason::ExpectedName)?;
        let alias: Option<Span> = match p.accept_text(Kind::Ident, Self::AS_KEYWORD) {
            Some(_) => Some(expect(p, Kind::Ident, ParseErrorReason::ExpectedTypeName)?),
            None => None,
        };
        let semi: Span = expect(p, Kind::Semi, ParseErrorReason::ExpectedSemicolon)?;
        let span: Span = Span::new(start.offset(), semi.end() - start.offset());
        Ok(Self { span, name, alias })
    }
}
