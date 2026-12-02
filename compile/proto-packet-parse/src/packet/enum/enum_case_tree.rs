use crate::{
    ConfigTree, Kind, MemberTree, ParseError, ParseErrorReason, ParseMember, TypeTagTree, expect,
    parse_deprecated, parse_tag_number,
};
use lex::lexer::Span;
use lex::parser::Parser;

/// A parsed enum case.
#[must_use]
#[derive(Clone, Eq, PartialEq, Debug)]
pub struct EnumCaseTree {
    /// The comments above the case.
    pub comments: Vec<Span>,

    /// The `deprecated` keyword.
    pub deprecated: Option<Span>,

    /// The name of the case.
    pub case_name: Span,

    /// The tag number.
    pub tag_number: Span,

    /// The config.
    pub config: Vec<ConfigTree>,
}

impl MemberTree for EnumCaseTree {
    fn member_name(&self) -> Span {
        self.case_name
    }

    fn deprecated(&self) -> Option<Span> {
        self.deprecated
    }

    fn tag_number(&self) -> Option<Span> {
        Some(self.tag_number)
    }

    fn type_tags(&self) -> Vec<&TypeTagTree> {
        Vec::default()
    }

    fn config(&self) -> &[ConfigTree] {
        self.config.as_slice()
    }
}

impl ParseMember for EnumCaseTree {
    //! # Note
    //! - A type gets its own error, clearer than expecting a `=`.

    const TYPE_KEYWORD: &'static str = "enum";

    fn parse(p: &mut Parser<'_, Kind>) -> Result<Self, ParseError> {
        let comments: Vec<Span> = p.leading_comments();
        let deprecated: Option<Span> = parse_deprecated(p)?;
        let case_name: Span = expect(p, Kind::Ident, ParseErrorReason::ExpectedCaseName)?;
        if p.check(Kind::Colon) {
            return Err(ParseError::new(
                p.peek().span(),
                ParseErrorReason::UnexpectedCaseType,
            ));
        }
        let tag_number: Span =
            parse_tag_number(p, case_name, ParseErrorReason::MissingCaseTagNumber)?;
        let config: Vec<ConfigTree> = ConfigTree::parse_block(p)?;
        expect(p, Kind::Semi, ParseErrorReason::ExpectedSemicolon)?;
        Ok(Self {
            comments,
            deprecated,
            case_name,
            tag_number,
            config,
        })
    }
}
