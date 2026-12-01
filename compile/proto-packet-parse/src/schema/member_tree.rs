use crate::{Kind, ParseError, TypeTagTree};
use lex::lexer::Span;
use lex::parser::Parser;

/// A parsed member of a type declaration. (ex: a struct field)
pub trait MemberTree: Sized {
    /// The keyword that starts the type declarations with this kind of member. (ex: `struct`)
    const TYPE_KEYWORD: &'static str;

    /// Gets the name.
    fn member_name(&self) -> Span;

    /// Gets the type tags. (ex: the request & the response of a call)
    fn type_tags(&self) -> Vec<&TypeTagTree>;

    /// Parses a member.
    fn parse(p: &mut Parser<'_, Kind>) -> Result<Self, ParseError>;
}
