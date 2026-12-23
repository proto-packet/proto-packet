use crate::{ConfigTree, Kind, ParseError, ReservedTree};
use lex::lexer::Token;
use lex::parser::Parser;

/// Parses the config and the reserved statements at the start of the body of a type.
///
/// # Note
/// - The config and the reserved statements can be in any order.
pub(crate) fn parse_leading(
    p: &mut Parser<'_, Kind>,
) -> Result<(Vec<ConfigTree>, Vec<ReservedTree>), ParseError> {
    let mut config: Vec<ConfigTree> = Vec::default();
    let mut reserved: Vec<ReservedTree> = Vec::default();
    loop {
        if ConfigTree::is_next(p) {
            config.push(ConfigTree::parse(p)?);
        } else if ReservedTree::is_next(p) {
            reserved.push(ReservedTree::parse(p)?);
        } else {
            return Ok((config, reserved));
        }
    }
}

/// Parses the members of a type up to its `}`.
///
/// # Note
/// - An error in a member is added to the `errors`, and the parser goes on after the member.
pub(crate) fn parse_members<M>(
    p: &mut Parser<'_, Kind>,
    errors: &mut Vec<ParseError>,
    parse_member: fn(&mut Parser<'_, Kind>) -> Result<M, ParseError>,
) -> Vec<M> {
    let mut members: Vec<M> = Vec::default();
    while !p.check(Kind::RBrace) && !p.check(Kind::EndOfFile) {
        match expect_no_leading(p).and_then(|()| parse_member(p)) {
            Ok(member) => members.push(member),
            Err(error) => {
                errors.push(error);
                skip_member(p);
            }
        }
    }
    members
}

/// Fails if a config or a reserved statement is next.
fn expect_no_leading(p: &Parser<'_, Kind>) -> Result<(), ParseError> {
    ConfigTree::expect_none(p).and_then(|()| ReservedTree::expect_none(p))
}

/// Skips the rest of a member after an error.
///
/// # Note
/// - Skipping stops after the next `;`, at the `}` of the type or at the end of the file.
/// - A config block is skipped whole.
/// - A `}` followed by a `;` ends the config of the member, even for an error in the block.
fn skip_member(p: &mut Parser<'_, Kind>) {
    let mut depth: usize = 0;
    loop {
        match p.peek().kind() {
            Kind::EndOfFile => return,
            Kind::Semi if depth == 0 => {
                p.advance();
                return;
            }
            Kind::LBrace => depth += 1,
            Kind::RBrace if depth > 0 => depth -= 1,
            Kind::RBrace => {
                if p.lookahead(1)
                    .is_some_and(|next: Token<Kind>| next.kind() == Kind::Semi)
                {
                    p.advance();
                    p.advance();
                }
                return;
            }
            _ => {}
        }
        p.advance();
    }
}
