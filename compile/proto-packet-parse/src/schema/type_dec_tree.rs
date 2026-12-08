use crate::{
    ConfigTree, EnumTree, Kind, MemberTree, MessageTree, ParseError, ParseErrorReason,
    ReservedTree, ServiceTree, StructTree, VariantTree, expected,
};
use lex::lexer::{Span, Token};
use lex::parser::Parser;

/// A parsed type declaration.
#[must_use]
#[derive(Clone, Eq, PartialEq, Debug)]
pub enum TypeDecTree {
    /// A struct.
    Struct(StructTree),

    /// A message.
    Message(MessageTree),

    /// An enum.
    Enum(EnumTree),

    /// A variant.
    Variant(VariantTree),

    /// A service.
    Service(ServiceTree),
}

impl TypeDecTree {
    //! Constants

    /// The keywords that start a type declaration.
    pub const KEYWORDS: [&'static str; 5] = [
        StructTree::KEYWORD,
        MessageTree::KEYWORD,
        EnumTree::KEYWORD,
        VariantTree::KEYWORD,
        ServiceTree::KEYWORD,
    ];

    /// The keyword in front of a deprecated type declaration or member.
    pub const DEPRECATED_KEYWORD: &'static str = "deprecated";

    /// The start of a comment, which the span of a comment leaves out.
    const COMMENT_START: &'static str = "//";
}

impl TypeDecTree {
    //! Properties

    /// Gets the keyword that starts the type declaration. (ex: `struct`)
    pub const fn keyword(&self) -> &'static str {
        match self {
            Self::Struct(_) => StructTree::KEYWORD,
            Self::Message(_) => MessageTree::KEYWORD,
            Self::Enum(_) => EnumTree::KEYWORD,
            Self::Variant(_) => VariantTree::KEYWORD,
            Self::Service(_) => ServiceTree::KEYWORD,
        }
    }

    /// Gets the type name.
    pub const fn type_name(&self) -> Span {
        match self {
            Self::Struct(structure) => structure.type_name,
            Self::Message(message) => message.type_name,
            Self::Enum(enumeration) => enumeration.type_name,
            Self::Variant(variant) => variant.type_name,
            Self::Service(service) => service.type_name,
        }
    }

    /// Gets the comments above the type declaration.
    pub fn comments(&self) -> &[Span] {
        match self {
            Self::Struct(structure) => structure.comments.as_slice(),
            Self::Message(message) => message.comments.as_slice(),
            Self::Enum(enumeration) => enumeration.comments.as_slice(),
            Self::Variant(variant) => variant.comments.as_slice(),
            Self::Service(service) => service.comments.as_slice(),
        }
    }

    /// Gets the span from the first keyword to the closing brace.
    pub const fn span(&self) -> Span {
        match self {
            Self::Struct(structure) => structure.span,
            Self::Message(message) => message.span,
            Self::Enum(enumeration) => enumeration.span,
            Self::Variant(variant) => variant.span,
            Self::Service(service) => service.span,
        }
    }

    /// Gets the span from the start of the first comment above to the closing brace.
    pub fn span_with_comments(&self) -> Span {
        match self.comments().first() {
            Some(first) => {
                let start: u32 = Self::COMMENT_START.len() as u32;
                Span::new(first.offset() - start, first.len() + start).combine(self.span())
            }
            None => self.span(),
        }
    }

    /// Gets the `deprecated` keyword.
    pub const fn deprecated(&self) -> Option<Span> {
        match self {
            Self::Struct(structure) => structure.deprecated,
            Self::Message(message) => message.deprecated,
            Self::Enum(enumeration) => enumeration.deprecated,
            Self::Variant(variant) => variant.deprecated,
            Self::Service(service) => service.deprecated,
        }
    }

    /// Gets the config.
    pub fn config(&self) -> &[ConfigTree] {
        match self {
            Self::Struct(structure) => structure.config.as_slice(),
            Self::Message(message) => message.config.as_slice(),
            Self::Enum(enumeration) => enumeration.config.as_slice(),
            Self::Variant(variant) => variant.config.as_slice(),
            Self::Service(service) => service.config.as_slice(),
        }
    }

    /// Gets the reserved statements.
    pub fn reserved(&self) -> &[ReservedTree] {
        match self {
            Self::Struct(structure) => structure.reserved.as_slice(),
            Self::Message(message) => message.reserved.as_slice(),
            Self::Enum(enumeration) => enumeration.reserved.as_slice(),
            Self::Variant(variant) => variant.reserved.as_slice(),
            Self::Service(service) => service.reserved.as_slice(),
        }
    }

    /// Gets the members: the fields, the cases or the calls.
    pub fn members(&self) -> Vec<&dyn MemberTree> {
        match self {
            Self::Struct(structure) => dyn_members(structure.members.as_slice()),
            Self::Message(message) => dyn_members(message.members.as_slice()),
            Self::Enum(enumeration) => dyn_members(enumeration.members.as_slice()),
            Self::Variant(variant) => dyn_members(variant.members.as_slice()),
            Self::Service(service) => dyn_members(service.members.as_slice()),
        }
    }

    /// Gets the member with the `member_name` in the `source`.
    pub fn member_with_name(&self, source: &str, member_name: &str) -> Option<&dyn MemberTree> {
        match self {
            Self::Struct(structure) => Some(structure.member_with_name(source, member_name)?),
            Self::Message(message) => Some(message.member_with_name(source, member_name)?),
            Self::Enum(enumeration) => Some(enumeration.member_with_name(source, member_name)?),
            Self::Variant(variant) => Some(variant.member_with_name(source, member_name)?),
            Self::Service(service) => Some(service.member_with_name(source, member_name)?),
        }
    }
}

impl TypeDecTree {
    //! Parse

    /// Checks if a type declaration is next.
    #[must_use]
    pub fn is_next(p: &Parser<'_, Kind>) -> bool {
        Self::next_keyword(p).is_some()
    }

    /// Gets the keyword of the type declaration that is next, after its `deprecated` keywords.
    ///
    /// # Note
    /// - A second `deprecated` is skipped here, so the type declaration reports it.
    fn next_keyword<'a>(p: &Parser<'a, Kind>) -> Option<&'a str> {
        let token_at = |offset: usize| -> Option<Token<Kind>> {
            if offset == 0 {
                Some(p.peek())
            } else {
                p.lookahead(offset)
            }
        };
        let is_name = |token: &Token<Kind>| -> bool { token.kind() == Kind::Ident };
        let mut offset: usize = 0;
        loop {
            let token: Token<Kind> = token_at(offset)?;
            let text: &'a str = p.text(token.span());
            if !is_name(&token) {
                return None;
            }
            if text == Self::DEPRECATED_KEYWORD
                && token_at(offset + 1).is_some_and(|next: Token<Kind>| is_name(&next))
            {
                offset += 1;
                continue;
            }
            return Self::KEYWORDS.contains(&text).then_some(text);
        }
    }

    /// Parses a type declaration.
    ///
    /// # Note
    /// - An error in a member is added to the `errors`, & the parser goes on after the member.
    pub fn parse(
        p: &mut Parser<'_, Kind>,
        errors: &mut Vec<ParseError>,
    ) -> Result<Self, ParseError> {
        match Self::next_keyword(p) {
            Some(StructTree::KEYWORD) => Ok(Self::Struct(StructTree::parse(p, errors)?)),
            Some(MessageTree::KEYWORD) => Ok(Self::Message(MessageTree::parse(p, errors)?)),
            Some(EnumTree::KEYWORD) => Ok(Self::Enum(EnumTree::parse(p, errors)?)),
            Some(VariantTree::KEYWORD) => Ok(Self::Variant(VariantTree::parse(p, errors)?)),
            Some(ServiceTree::KEYWORD) => Ok(Self::Service(ServiceTree::parse(p, errors)?)),
            _ => Err(expected(p, ParseErrorReason::ExpectedTypeDeclaration)),
        }
    }
}

/// Gets each of the `members` as a member of any type declaration.
fn dyn_members<M>(members: &[M]) -> Vec<&dyn MemberTree>
where
    M: MemberTree,
{
    members
        .iter()
        .map(|member: &M| member as &dyn MemberTree)
        .collect()
}
