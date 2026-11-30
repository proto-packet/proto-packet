use crate::{
    EnumTree, Kind, MessageTree, ParseError, ParseErrorReason, ServiceTree, StructTree,
    VariantTree, expected,
};
use lex::lexer::Span;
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
}

impl TypeDecTree {
    //! Properties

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
}

impl TypeDecTree {
    //! Parse

    /// Checks if a type declaration is next.
    #[must_use]
    pub fn is_next(p: &Parser<'_, Kind>) -> bool {
        Self::KEYWORDS
            .iter()
            .any(|keyword: &&str| p.check_text(Kind::Ident, keyword))
    }

    /// Parses a type declaration.
    ///
    /// # Note
    /// - An error in a member is added to the `errors`, & the parser goes on after the member.
    pub fn parse(
        p: &mut Parser<'_, Kind>,
        errors: &mut Vec<ParseError>,
    ) -> Result<Self, ParseError> {
        if p.check_text(Kind::Ident, StructTree::KEYWORD) {
            Ok(Self::Struct(StructTree::parse(p, errors)?))
        } else if p.check_text(Kind::Ident, MessageTree::KEYWORD) {
            Ok(Self::Message(MessageTree::parse(p, errors)?))
        } else if p.check_text(Kind::Ident, EnumTree::KEYWORD) {
            Ok(Self::Enum(EnumTree::parse(p, errors)?))
        } else if p.check_text(Kind::Ident, VariantTree::KEYWORD) {
            Ok(Self::Variant(VariantTree::parse(p, errors)?))
        } else if p.check_text(Kind::Ident, ServiceTree::KEYWORD) {
            Ok(Self::Service(ServiceTree::parse(p, errors)?))
        } else {
            Err(expected(p, ParseErrorReason::ExpectedTypeDeclaration))
        }
    }
}
