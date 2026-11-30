use crate::{Kind, ParseError};
use lex::parser::Parser;

/// A parsed member of a type declaration. (ex: a struct field)
pub trait MemberTree: Sized {
    /// The keyword that starts the type declarations with this kind of member. (ex: `struct`)
    const TYPE_KEYWORD: &'static str;

    /// Parses a member.
    fn parse(p: &mut Parser<'_, Kind>) -> Result<Self, ParseError>;
}
