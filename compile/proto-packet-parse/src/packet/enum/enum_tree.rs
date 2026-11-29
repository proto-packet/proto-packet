use crate::{
    ConfigTree, EnumCaseTree, Kind, ParseError, ParseErrorReason, ReservedTree, expect,
    expect_keyword, parse_leading, parse_members,
};
use lex::lexer::Span;
use lex::parser::Parser;

/// A parsed enum.
#[must_use]
#[derive(Clone, Eq, PartialEq, Debug)]
pub struct EnumTree {
    /// The comments above the enum.
    pub comments: Vec<Span>,

    /// The span from the `enum` keyword to the closing brace.
    pub span: Span,

    /// The name of the enum.
    pub type_name: Span,

    /// The config.
    pub config: Vec<ConfigTree>,

    /// The reserved statements.
    pub reserved: Vec<ReservedTree>,

    /// The cases.
    pub cases: Vec<EnumCaseTree>,
}

impl EnumTree {
    //! Constants

    /// The keyword that starts an enum.
    pub const KEYWORD: &'static str = "enum";
}

impl EnumTree {
    //! Parse

    /// Parses an enum.
    ///
    /// # Note
    /// - An error in a case is added to the `errors`, & the parser goes on after the case.
    pub fn parse(
        p: &mut Parser<'_, Kind>,
        errors: &mut Vec<ParseError>,
    ) -> Result<Self, ParseError> {
        let comments: Vec<Span> = p.leading_comments();
        let start: Span =
            expect_keyword(p, Self::KEYWORD, ParseErrorReason::ExpectedTypeDeclaration)?;
        let type_name: Span = expect(p, Kind::Ident, ParseErrorReason::ExpectedTypeName)?;
        expect(p, Kind::LBrace, ParseErrorReason::ExpectedOpenBrace)?;
        let (config, reserved): (Vec<ConfigTree>, Vec<ReservedTree>) = parse_leading(p)?;
        let cases: Vec<EnumCaseTree> = parse_members(p, errors, EnumCaseTree::parse);
        let end: Span = expect(p, Kind::RBrace, ParseErrorReason::ExpectedCloseBrace)?;
        Ok(Self {
            comments,
            span: start.combine(end),
            type_name,
            config,
            reserved,
            cases,
        })
    }
}
