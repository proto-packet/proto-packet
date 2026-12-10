use crate::LineIndex;
use lex::lexer::{Span, Token};
use lsp_types::{FoldingRange, FoldingRangeKind, Position};
use proto_packet_parse::{ImportTree, Kind, SchemaFileTree};

/// A finder of the ranges of a schema file that an editor can fold.
///
/// # Note
/// - A body in braces is folded inside its braces. (ex: a type declaration)
/// - A run of comments on lines of their own is folded to its first line.
/// - The imports are folded to the first import.
/// - A range is only folded when it spans lines.
#[derive(Copy, Clone, Debug)]
pub(crate) struct FoldingRangeFinder<'a> {
    source: &'a str,
    lines: &'a LineIndex<'a>,
    is_line_folding_only: bool,
}

impl<'a> FoldingRangeFinder<'a> {
    //! Construction

    /// Creates a new [FoldingRangeFinder] of the schema file with the `source` & its `lines`.
    ///
    /// # Note
    /// - A client whose folding `is_line_folding_only` folds whole lines. (ex: VS Code)
    /// - So the line of a `}` isn't in the range of its body.
    pub(crate) const fn new(
        source: &'a str,
        lines: &'a LineIndex<'a>,
        is_line_folding_only: bool,
    ) -> Self {
        Self {
            source,
            lines,
            is_line_folding_only,
        }
    }
}

impl FoldingRangeFinder<'_> {
    //! Find

    /// Finds the folding ranges of the schema file with the parsed `tree`, in order.
    pub(crate) fn find(&self, tree: &SchemaFileTree) -> Vec<FoldingRange> {
        let tokens: Vec<Token<Kind>> = Kind::lexer()
            .lex(self.source)
            .into_iter()
            .filter(|token: &Token<Kind>| token.kind() != Kind::Whitespace)
            .collect();
        let mut ranges: Vec<FoldingRange> = self.imports(tree.imports.as_slice());
        ranges.extend(self.bodies(tokens.as_slice()));
        ranges.extend(self.comments(tokens.as_slice()));
        ranges.sort_by_key(|range: &FoldingRange| (range.start_line, range.end_line));
        ranges
    }

    /// Gets the range of the `imports`, from the line of the first to the line of the last.
    fn imports(&self, imports: &[ImportTree]) -> Vec<FoldingRange> {
        let (Some(first), Some(last)) = (imports.first(), imports.last()) else {
            return Vec::default();
        };
        let start: u32 = self.position(first.name.span().offset()).line;
        let end: u32 = self.position(last.name.span().end()).line;
        self.lines_range(start, end, FoldingRangeKind::Imports)
            .into_iter()
            .collect()
    }

    /// Gets the range of each body in braces of the `tokens`.
    fn bodies(&self, tokens: &[Token<Kind>]) -> Vec<FoldingRange> {
        let mut opens: Vec<Span> = Vec::default();
        let mut ranges: Vec<FoldingRange> = Vec::default();
        for token in tokens {
            match token.kind() {
                Kind::LBrace => opens.push(token.span()),
                Kind::RBrace => {
                    if let Some(open) = opens.pop()
                        && let Some(range) = self.body(open, token.span())
                    {
                        ranges.push(range);
                    }
                }
                _ => {}
            }
        }
        ranges
    }

    /// Gets the range of the body between the `open` & the `close` braces.
    fn body(&self, open: Span, close: Span) -> Option<FoldingRange> {
        let start: Position = self.position(open.end());
        let end: Position = self.position(close.offset());
        if self.is_line_folding_only {
            return self.lines_range(
                start.line,
                end.line.checked_sub(1)?,
                FoldingRangeKind::Region,
            );
        }
        (start.line < end.line).then_some(FoldingRange {
            start_line: start.line,
            start_character: Some(start.character),
            end_line: end.line,
            end_character: Some(end.character),
            kind: Some(FoldingRangeKind::Region),
            collapsed_text: None,
        })
    }

    /// Gets the range of each run of comments of the `tokens` that are on lines of their own.
    fn comments(&self, tokens: &[Token<Kind>]) -> Vec<FoldingRange> {
        let mut runs: Vec<(u32, u32)> = Vec::default();
        let mut previous_line: Option<u32> = None;
        for token in tokens {
            let line: u32 = self.position(token.span().offset()).line;
            let is_own_line: bool = previous_line.is_none_or(|previous: u32| previous < line);
            if token.kind() == Kind::LineComment && is_own_line {
                match runs.last_mut() {
                    Some((_, end)) if *end + 1 == line && previous_line == Some(*end) => {
                        *end = line
                    }
                    _ => runs.push((line, line)),
                }
            }
            previous_line = Some(self.position(self.end(*token)).line);
        }
        runs.into_iter()
            .filter_map(|(start, end): (u32, u32)| {
                self.lines_range(start, end, FoldingRangeKind::Comment)
            })
            .collect()
    }

    /// Gets the range of the `kind` from the end of the `start` line to the end of the `end` line.
    ///
    /// There is no range unless the lines differ.
    fn lines_range(&self, start: u32, end: u32, kind: FoldingRangeKind) -> Option<FoldingRange> {
        (start < end).then_some(FoldingRange {
            start_line: start,
            start_character: None,
            end_line: end,
            end_character: None,
            kind: Some(kind),
            collapsed_text: None,
        })
    }

    /// Gets the end of the `token`, without the end of its line.
    fn end(&self, token: Token<Kind>) -> u32 {
        let text: &str = token.span().text(self.source);
        token.span().offset() + text.trim_end().len() as u32
    }

    /// Gets the position of the byte `offset`.
    fn position(&self, offset: u32) -> Position {
        self.lines.range(Span::new(offset, 0)).start
    }
}
