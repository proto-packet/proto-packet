use crate::{
    ConfigTree, Kind, MemberTree, ParseError, ParseErrorReason, ParseMember, TypeTagTree, expect,
    parse_box, parse_deprecated,
};
use lex::lexer::Span;
use lex::parser::Parser;

/// A parsed struct field.
#[must_use]
#[derive(Clone, Eq, PartialEq, Debug)]
pub struct StructFieldTree {
    /// The comments above the field.
    pub comments: Vec<Span>,

    /// The `deprecated` keyword.
    pub deprecated: Option<Span>,

    /// The name of the field.
    pub field_name: Span,

    /// The `box` keyword.
    pub boxed: Option<Span>,

    /// The type tag.
    pub type_tag: TypeTagTree,

    /// The config.
    pub config: Vec<ConfigTree>,
}

impl MemberTree for StructFieldTree {
    fn member_name(&self) -> Span {
        self.field_name
    }

    fn deprecated(&self) -> Option<Span> {
        self.deprecated
    }

    fn tag_number(&self) -> Option<Span> {
        None
    }

    fn type_tags(&self) -> Vec<&TypeTagTree> {
        vec![&self.type_tag]
    }

    fn config(&self) -> &[ConfigTree] {
        self.config.as_slice()
    }
}

impl ParseMember for StructFieldTree {
    //! # Note
    //! - A tag number gets its own error, clearer than expecting a `;`.

    const TYPE_KEYWORD: &'static str = "struct";

    fn parse(p: &mut Parser<'_, Kind>) -> Result<Self, ParseError> {
        let comments: Vec<Span> = p.leading_comments();
        let deprecated: Option<Span> = parse_deprecated(p)?;
        let field_name: Span = expect(p, Kind::Ident, ParseErrorReason::ExpectedFieldName)?;
        expect(p, Kind::Colon, ParseErrorReason::ExpectedColon)?;
        let boxed: Option<Span> = parse_box(p)?;
        let type_tag: TypeTagTree = TypeTagTree::parse(p)?;
        if p.check(Kind::Equals) {
            return Err(ParseError::new(
                Self::equals_span(p),
                ParseErrorReason::UnexpectedTagNumber,
            ));
        }
        let config: Vec<ConfigTree> = ConfigTree::parse_block(p)?;
        expect(p, Kind::Semi, ParseErrorReason::ExpectedSemicolon)?;
        Ok(Self {
            comments,
            deprecated,
            field_name,
            boxed,
            type_tag,
            config,
        })
    }
}

impl StructFieldTree {
    //! Parse

    /// Gets the span of the `=` the parser is on, with the tag number after it.
    fn equals_span(p: &Parser<'_, Kind>) -> Span {
        let equals: Span = p.peek().span();
        match p.lookahead(1) {
            Some(next) if next.kind() == Kind::Digits => equals.combine(next.span()),
            _ => equals,
        }
    }
}
