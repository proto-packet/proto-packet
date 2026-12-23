use crate::{ConfigTree, MemberTree, TypeTagTree};
use lex::lexer::Span;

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
