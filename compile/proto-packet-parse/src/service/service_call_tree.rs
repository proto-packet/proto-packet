use crate::{
    ConfigTree, Kind, MemberTree, ParseError, ParseErrorReason, ParseMember, TypeTagTree, expect,
    expect_keyword, parse_deprecated,
};
use lex::lexer::Span;
use lex::parser::Parser;

/// A parsed call of a service. (ex: `greet: GreetRequest returns GreetResponse;`)
#[must_use]
#[derive(Clone, Eq, PartialEq, Debug)]
pub struct ServiceCallTree {
    /// The comments above the call.
    pub comments: Vec<Span>,

    /// The `deprecated` keyword.
    pub deprecated: Option<Span>,

    /// The name of the call.
    pub call_name: Span,

    /// The type tag of the request.
    pub request: TypeTagTree,

    /// The type tag of the response.
    pub response: TypeTagTree,

    /// The config.
    pub config: Vec<ConfigTree>,
}

impl ServiceCallTree {
    //! Constants

    /// The keyword between the request and the response.
    pub const RETURNS_KEYWORD: &'static str = "returns";
}

impl MemberTree for ServiceCallTree {
    fn member_name(&self) -> Span {
        self.call_name
    }

    fn deprecated(&self) -> Option<Span> {
        self.deprecated
    }

    fn tag_number(&self) -> Option<Span> {
        None
    }

    fn type_tags(&self) -> Vec<&TypeTagTree> {
        vec![&self.request, &self.response]
    }

    fn config(&self) -> &[ConfigTree] {
        self.config.as_slice()
    }
}

impl ParseMember for ServiceCallTree {
    const TYPE_KEYWORD: &'static str = "service";

    fn parse(p: &mut Parser<'_, Kind>) -> Result<Self, ParseError> {
        let comments: Vec<Span> = p.leading_comments();
        let deprecated: Option<Span> = parse_deprecated(p)?;
        let call_name: Span = expect(p, Kind::Ident, ParseErrorReason::ExpectedCallName)?;
        expect(p, Kind::Colon, ParseErrorReason::ExpectedColon)?;
        let request: TypeTagTree = TypeTagTree::parse(p)?;
        expect_keyword(p, Self::RETURNS_KEYWORD, ParseErrorReason::ExpectedReturns)?;
        let response: TypeTagTree = TypeTagTree::parse(p)?;
        let config: Vec<ConfigTree> = ConfigTree::parse_block(p)?;
        expect(p, Kind::Semi, ParseErrorReason::ExpectedSemicolon)?;
        Ok(Self {
            comments,
            deprecated,
            call_name,
            request,
            response,
            config,
        })
    }
}
