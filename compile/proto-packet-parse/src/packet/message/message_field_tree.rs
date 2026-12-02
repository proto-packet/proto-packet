use crate::{
    ConfigTree, Kind, MemberTree, ParseError, ParseErrorReason, ParseMember, TypeTagTree, expect,
    parse_box, parse_deprecated, parse_tag_number,
};
use lex::lexer::Span;
use lex::parser::Parser;

/// A parsed message field.
#[must_use]
#[derive(Clone, Eq, PartialEq, Debug)]
pub struct MessageFieldTree {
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

    /// The tag number.
    pub tag_number: Span,

    /// The config.
    pub config: Vec<ConfigTree>,
}

impl MemberTree for MessageFieldTree {
    fn member_name(&self) -> Span {
        self.field_name
    }

    fn deprecated(&self) -> Option<Span> {
        self.deprecated
    }

    fn tag_number(&self) -> Option<Span> {
        Some(self.tag_number)
    }

    fn type_tags(&self) -> Vec<&TypeTagTree> {
        vec![&self.type_tag]
    }

    fn config(&self) -> &[ConfigTree] {
        self.config.as_slice()
    }
}

impl ParseMember for MessageFieldTree {
    const TYPE_KEYWORD: &'static str = "message";

    fn parse(p: &mut Parser<'_, Kind>) -> Result<Self, ParseError> {
        let comments: Vec<Span> = p.leading_comments();
        let deprecated: Option<Span> = parse_deprecated(p)?;
        let field_name: Span = expect(p, Kind::Ident, ParseErrorReason::ExpectedFieldName)?;
        expect(p, Kind::Colon, ParseErrorReason::ExpectedColon)?;
        let boxed: Option<Span> = parse_box(p)?;
        let type_tag: TypeTagTree = TypeTagTree::parse(p)?;
        let tag_number: Span =
            parse_tag_number(p, field_name, ParseErrorReason::MissingFieldTagNumber)?;
        let config: Vec<ConfigTree> = ConfigTree::parse_block(p)?;
        expect(p, Kind::Semi, ParseErrorReason::ExpectedSemicolon)?;
        Ok(Self {
            comments,
            deprecated,
            field_name,
            boxed,
            type_tag,
            tag_number,
            config,
        })
    }
}
