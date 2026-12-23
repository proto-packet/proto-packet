use crate::{ConfigTree, MemberTree, TypeTagTree};
use lex::lexer::Span;

/// A parsed sub-service of a service. (ex: `carts: Carts;`)
#[must_use]
#[derive(Clone, Eq, PartialEq, Debug)]
pub struct SubServiceTree {
    /// The comments above the sub-service.
    pub comments: Vec<Span>,

    /// The `deprecated` keyword.
    pub deprecated: Option<Span>,

    /// The name of the sub-service.
    pub call_name: Span,

    /// The type tag that names the service.
    pub service: TypeTagTree,

    /// The config.
    pub config: Vec<ConfigTree>,
}

impl MemberTree for SubServiceTree {
    fn member_name(&self) -> Span {
        self.call_name
    }

    fn deprecated(&self) -> Option<Span> {
        self.deprecated
    }

    fn is_sub_service(&self) -> bool {
        true
    }

    fn tag_number(&self) -> Option<Span> {
        None
    }

    fn type_tags(&self) -> Vec<&TypeTagTree> {
        vec![&self.service]
    }

    fn config(&self) -> &[ConfigTree] {
        self.config.as_slice()
    }
}
