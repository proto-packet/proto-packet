use crate::{
    ConfigTree, Kind, ParseError, ParseErrorReason, ReservedTree, ServiceCallTree, expect,
    expect_keyword, parse_leading, parse_members,
};
use lex::lexer::Span;
use lex::parser::Parser;

/// A parsed service.
#[must_use]
#[derive(Clone, Eq, PartialEq, Debug)]
pub struct ServiceTree {
    /// The comments above the service.
    pub comments: Vec<Span>,

    /// The span from the `service` keyword to the closing brace.
    pub span: Span,

    /// The name of the service.
    pub type_name: Span,

    /// The config.
    pub config: Vec<ConfigTree>,

    /// The reserved statements.
    pub reserved: Vec<ReservedTree>,

    /// The calls.
    pub calls: Vec<ServiceCallTree>,
}

impl ServiceTree {
    //! Constants

    /// The keyword that starts a service.
    pub const KEYWORD: &'static str = "service";
}

impl ServiceTree {
    //! Parse

    /// Parses a service.
    ///
    /// # Note
    /// - An error in a call is added to the `errors`, & the parser goes on after the call.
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
        let calls: Vec<ServiceCallTree> = parse_members(p, errors, ServiceCallTree::parse);
        let end: Span = expect(p, Kind::RBrace, ParseErrorReason::ExpectedCloseBrace)?;
        Ok(Self {
            comments,
            span: start.combine(end),
            type_name,
            config,
            reserved,
            calls,
        })
    }
}
