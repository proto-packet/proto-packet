use crate::{ConfigTree, TypeTagTree};
use lex::lexer::Span;

/// A parsed member of a type declaration. (ex: a struct field)
pub trait MemberTree {
    /// Gets the name.
    fn member_name(&self) -> Span;

    /// Gets the `deprecated` keyword.
    fn deprecated(&self) -> Option<Span>;

    /// Gets the tag number, which a struct field and a call don't have.
    fn tag_number(&self) -> Option<Span>;

    /// Gets the type tags. (ex: the request and the response of a call)
    fn type_tags(&self) -> Vec<&TypeTagTree>;

    /// Gets the config.
    fn config(&self) -> &[ConfigTree];
}
