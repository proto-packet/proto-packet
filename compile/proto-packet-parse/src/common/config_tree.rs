use crate::{
    ConfigValueTree, Kind, NameTree, ParseError, ParseErrorReason, expect, expect_keyword,
};
use lex::lexer::Token;
use lex::parser::Parser;

/// A parsed config statement. (ex: `config rust.name = "Vec3";`)
#[must_use]
#[derive(Clone, Eq, PartialEq, Debug)]
pub struct ConfigTree {
    /// The name.
    pub name: NameTree,

    /// The value.
    pub value: ConfigValueTree,
}

impl ConfigTree {
    //! Constants

    /// The keyword that starts a config statement.
    pub const KEYWORD: &'static str = "config";
}

impl ConfigTree {
    //! Parse

    /// Checks if a config statement is next.
    ///
    /// # Note
    /// - Keywords are lexed as names, so `config` is the keyword only when a name follows it.
    #[must_use]
    pub fn is_next(p: &Parser<'_, Kind>) -> bool {
        p.check_text(Kind::Ident, Self::KEYWORD)
            && p.lookahead(1)
                .is_some_and(|next: Token<Kind>| next.kind() == Kind::Ident)
    }

    /// Parses a config statement.
    pub fn parse(p: &mut Parser<'_, Kind>) -> Result<Self, ParseError> {
        expect_keyword(p, Self::KEYWORD, ParseErrorReason::ExpectedConfig)?;
        let name: NameTree = NameTree::parse(p, ParseErrorReason::ExpectedConfigName)?;
        expect(p, Kind::Equals, ParseErrorReason::ExpectedEquals)?;
        let value: ConfigValueTree = ConfigValueTree::parse(p)?;
        expect(p, Kind::Semi, ParseErrorReason::ExpectedSemicolon)?;
        Ok(Self { name, value })
    }

    /// Parses the block of config statements after a member.
    pub fn parse_block(p: &mut Parser<'_, Kind>) -> Result<Vec<Self>, ParseError> {
        let mut config: Vec<Self> = Vec::default();
        if p.accept(Kind::LBrace).is_none() {
            return Ok(config);
        }
        while !p.check(Kind::RBrace) && !p.check(Kind::EndOfFile) {
            match Self::parse(p) {
                Ok(statement) => config.push(statement),
                Err(error) => {
                    Self::skip_block(p);
                    return Err(error);
                }
            }
        }
        expect(p, Kind::RBrace, ParseErrorReason::ExpectedCloseBrace)?;
        Ok(config)
    }

    /// Skips tokens inside a config block up to its matching closing brace.
    fn skip_block(p: &mut Parser<'_, Kind>) {
        let mut depth: usize = 0;
        loop {
            match p.peek().kind() {
                Kind::EndOfFile => return,
                Kind::LBrace => depth += 1,
                Kind::RBrace if depth == 0 => return,
                Kind::RBrace => depth -= 1,
                _ => {}
            }
            p.advance();
        }
    }

    /// Fails if a config statement is next.
    pub fn expect_none(p: &Parser<'_, Kind>) -> Result<(), ParseError> {
        if Self::is_next(p) {
            Err(ParseError::new(
                p.peek().span(),
                ParseErrorReason::MisplacedConfig,
            ))
        } else {
            Ok(())
        }
    }
}
