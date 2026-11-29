use crate::{
    ConfigTree, Kind, MessageFieldTree, ParseError, ParseErrorReason, ReservedTree, expect,
    expect_keyword, parse_leading, parse_members,
};
use lex::lexer::Span;
use lex::parser::Parser;

/// A parsed message.
#[must_use]
#[derive(Clone, Eq, PartialEq, Debug)]
pub struct MessageTree {
    /// The comments above the message.
    pub comments: Vec<Span>,

    /// The span from the `message` keyword to the closing brace.
    pub span: Span,

    /// The name of the message.
    pub type_name: Span,

    /// The config.
    pub config: Vec<ConfigTree>,

    /// The reserved statements.
    pub reserved: Vec<ReservedTree>,

    /// The fields.
    pub fields: Vec<MessageFieldTree>,
}

impl MessageTree {
    //! Constants

    /// The keyword that starts a message.
    pub const KEYWORD: &'static str = "message";
}

impl MessageTree {
    //! Parse

    /// Parses a message.
    ///
    /// # Note
    /// - An error in a field is added to the `errors`, & the parser goes on after the field.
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
        let fields: Vec<MessageFieldTree> = parse_members(p, errors, MessageFieldTree::parse);
        let end: Span = expect(p, Kind::RBrace, ParseErrorReason::ExpectedCloseBrace)?;
        Ok(Self {
            comments,
            span: start.combine(end),
            type_name,
            config,
            reserved,
            fields,
        })
    }
}
