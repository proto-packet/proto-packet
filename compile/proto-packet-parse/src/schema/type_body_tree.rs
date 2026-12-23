use crate::{
    ConfigTree, Kind, ParseError, ParseErrorReason, ParseMember, ReservedTree, expect,
    expect_keyword, parse_deprecated, parse_leading, parse_members,
};
use lex::lexer::Span;
use lex::parser::Parser;

/// A parsed type declaration with a body of members. (ex: a struct and its fields)
#[must_use]
#[derive(Clone, Eq, PartialEq, Debug)]
pub struct TypeBodyTree<M> {
    /// The comments above the type declaration.
    pub comments: Vec<Span>,

    /// The span from the first keyword to the closing brace.
    pub span: Span,

    /// The `deprecated` keyword.
    pub deprecated: Option<Span>,

    /// The name of the type.
    pub type_name: Span,

    /// The config.
    pub config: Vec<ConfigTree>,

    /// The reserved statements.
    pub reserved: Vec<ReservedTree>,

    /// The members.
    pub members: Vec<M>,
}

impl<M> TypeBodyTree<M>
where
    M: ParseMember,
{
    //! Constants

    /// The keyword that starts the type declaration.
    pub const KEYWORD: &'static str = M::TYPE_KEYWORD;
}

impl<M> TypeBodyTree<M>
where
    M: ParseMember,
{
    //! Members

    /// Gets the member with the `member_name` in the `source`.
    pub fn member_with_name(&self, source: &str, member_name: &str) -> Option<&M> {
        self.members
            .iter()
            .find(|member: &&M| member.member_name().text(source) == member_name)
    }
}

impl<M> TypeBodyTree<M>
where
    M: ParseMember,
{
    //! Parse

    /// Parses a type declaration.
    ///
    /// # Note
    /// - An error in a member is added to the `errors`, and the parser goes on after the member.
    pub fn parse(
        p: &mut Parser<'_, Kind>,
        errors: &mut Vec<ParseError>,
    ) -> Result<Self, ParseError> {
        let comments: Vec<Span> = p.leading_comments();
        let deprecated: Option<Span> = parse_deprecated(p)?;
        let keyword: Span =
            expect_keyword(p, Self::KEYWORD, ParseErrorReason::ExpectedTypeDeclaration)?;
        let start: Span = deprecated.unwrap_or(keyword);
        let type_name: Span = expect(p, Kind::Ident, ParseErrorReason::ExpectedTypeName)?;
        expect(p, Kind::LBrace, ParseErrorReason::ExpectedOpenBrace)?;
        let (config, reserved): (Vec<ConfigTree>, Vec<ReservedTree>) = parse_leading(p)?;
        let members: Vec<M> = parse_members(p, errors, M::parse);
        let end: Span = expect(p, Kind::RBrace, ParseErrorReason::ExpectedCloseBrace)?;
        Ok(Self {
            comments,
            span: start.combine(end),
            deprecated,
            type_name,
            config,
            reserved,
            members,
        })
    }
}
