use crate::{
    ConfigTree, Kind, MemberTree, ParseError, ParseErrorReason, ParseMember, TypeTagTree, expect,
    parse_box, parse_deprecated, parse_tag_number,
};
use lex::lexer::Span;
use lex::parser::Parser;

/// A parsed variant case.
#[must_use]
#[derive(Clone, Eq, PartialEq, Debug)]
pub struct VariantCaseTree {
    /// The comments above the case.
    pub comments: Vec<Span>,

    /// The `deprecated` keyword.
    pub deprecated: Option<Span>,

    /// The name of the case.
    pub case_name: Span,

    /// The `box` keyword.
    pub boxed: Option<Span>,

    /// The type tag.
    pub type_tag: TypeTagTree,

    /// The tag number.
    pub tag_number: Span,

    /// The config.
    pub config: Vec<ConfigTree>,
}

impl MemberTree for VariantCaseTree {
    fn member_name(&self) -> Span {
        self.case_name
    }

    fn type_tags(&self) -> Vec<&TypeTagTree> {
        vec![&self.type_tag]
    }

    fn config(&self) -> &[ConfigTree] {
        self.config.as_slice()
    }
}

impl ParseMember for VariantCaseTree {
    //! # Note
    //! - A missing type gets its own error, clearer than expecting a `:`.

    const TYPE_KEYWORD: &'static str = "variant";

    fn parse(p: &mut Parser<'_, Kind>) -> Result<Self, ParseError> {
        let comments: Vec<Span> = p.leading_comments();
        let deprecated: Option<Span> = parse_deprecated(p)?;
        let case_name: Span = expect(p, Kind::Ident, ParseErrorReason::ExpectedCaseName)?;
        if p.check(Kind::Equals) {
            return Err(ParseError::new(
                case_name,
                ParseErrorReason::MissingCaseType,
            ));
        }
        expect(p, Kind::Colon, ParseErrorReason::ExpectedColon)?;
        let boxed: Option<Span> = parse_box(p)?;
        let type_tag: TypeTagTree = TypeTagTree::parse(p)?;
        let tag_number: Span =
            parse_tag_number(p, case_name, ParseErrorReason::MissingCaseTagNumber)?;
        let config: Vec<ConfigTree> = ConfigTree::parse_block(p)?;
        expect(p, Kind::Semi, ParseErrorReason::ExpectedSemicolon)?;
        Ok(Self {
            comments,
            deprecated,
            case_name,
            boxed,
            type_tag,
            tag_number,
            config,
        })
    }
}
