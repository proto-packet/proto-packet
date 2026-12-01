use crate::{Kind, MemberTree, ParseError};
use lex::parser::Parser;

/// A member a type body parses. (ex: a struct field)
pub trait ParseMember: MemberTree + Sized {
    /// The keyword that starts the type declarations with this kind of member. (ex: `struct`)
    const TYPE_KEYWORD: &'static str;

    /// Parses a member.
    fn parse(p: &mut Parser<'_, Kind>) -> Result<Self, ParseError>;
}
