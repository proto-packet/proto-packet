use crate::{
    ConfigTree, Kind, MemberTree, ParseError, ParseErrorReason, ParseMember, ServiceCallTree,
    SubServiceTree, TypeTagTree, expect, expect_keyword, parse_deprecated,
};
use lex::lexer::Span;
use lex::parser::Parser;

/// A parsed member of a service.
#[must_use]
#[derive(Clone, Eq, PartialEq, Debug)]
pub enum ServiceMemberTree {
    /// A call.
    Call(ServiceCallTree),

    /// A sub-service.
    SubService(SubServiceTree),
}

impl ServiceMemberTree {
    //! Properties

    /// Gets the call or the sub-service.
    fn member(&self) -> &dyn MemberTree {
        match self {
            Self::Call(call) => call,
            Self::SubService(sub_service) => sub_service,
        }
    }
}

impl MemberTree for ServiceMemberTree {
    fn member_name(&self) -> Span {
        self.member().member_name()
    }

    fn deprecated(&self) -> Option<Span> {
        self.member().deprecated()
    }

    fn is_sub_service(&self) -> bool {
        self.member().is_sub_service()
    }

    fn tag_number(&self) -> Option<Span> {
        self.member().tag_number()
    }

    fn type_tags(&self) -> Vec<&TypeTagTree> {
        self.member().type_tags()
    }

    fn config(&self) -> &[ConfigTree] {
        self.member().config()
    }
}

impl ServiceMemberTree {
    //! Parse

    /// Checks if the member with the `type_tag` ends without a response, like a sub-service.
    ///
    /// # Note
    /// - A sub-service names its service, so any other type tag is the request of a call.
    fn is_sub_service(p: &Parser<'_, Kind>, type_tag: &TypeTagTree) -> bool {
        matches!(type_tag, TypeTagTree::Name(_)) && (p.check(Kind::Semi) || p.check(Kind::LBrace))
    }
}

impl ParseMember for ServiceMemberTree {
    const TYPE_KEYWORD: &'static str = "service";

    fn parse(p: &mut Parser<'_, Kind>) -> Result<Self, ParseError> {
        let comments: Vec<Span> = p.leading_comments();
        let deprecated: Option<Span> = parse_deprecated(p)?;
        let call_name: Span = expect(p, Kind::Ident, ParseErrorReason::ExpectedCallName)?;
        expect(p, Kind::Colon, ParseErrorReason::ExpectedColon)?;
        let type_tag: TypeTagTree = TypeTagTree::parse(p)?;
        let response: Option<TypeTagTree> = if Self::is_sub_service(p, &type_tag) {
            None
        } else {
            expect_keyword(
                p,
                ServiceCallTree::RETURNS_KEYWORD,
                ParseErrorReason::ExpectedReturns,
            )?;
            Some(TypeTagTree::parse(p)?)
        };
        let config: Vec<ConfigTree> = ConfigTree::parse_block(p)?;
        expect(p, Kind::Semi, ParseErrorReason::ExpectedSemicolon)?;
        Ok(match response {
            Some(response) => Self::Call(ServiceCallTree {
                comments,
                deprecated,
                call_name,
                request: type_tag,
                response,
                config,
            }),
            None => Self::SubService(SubServiceTree {
                comments,
                deprecated,
                call_name,
                service: type_tag,
                config,
            }),
        })
    }
}
