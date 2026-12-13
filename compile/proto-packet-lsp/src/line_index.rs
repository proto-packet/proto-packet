use lex::lexer::Span;
use lsp_types::{Position, Range};

/// The starts of the lines of a source, which give the position of a byte offset.
#[derive(Clone, Debug)]
pub(crate) struct LineIndex<'a> {
    source: &'a str,
    line_starts: Vec<usize>,
}

impl<'a> LineIndex<'a> {
    //! Construction

    /// Creates a new [LineIndex] of the `source`.
    pub(crate) fn new(source: &'a str) -> Self {
        let mut line_starts: Vec<usize> = vec![0];
        line_starts.extend(
            source
                .bytes()
                .enumerate()
                .filter(|(_, byte): &(usize, u8)| *byte == b'\n')
                .map(|(offset, _): (usize, u8)| offset + 1),
        );
        Self {
            source,
            line_starts,
        }
    }
}

impl LineIndex<'_> {
    //! Positions

    /// Gets the range of the `span`.
    pub(crate) fn range(&self, span: Span) -> Range {
        Range::new(
            self.position(span.offset() as usize),
            self.position(span.end() as usize),
        )
    }

    /// Gets the span of the `range`.
    ///
    /// # Note
    /// - A range that ends before it starts is empty at its start.
    pub(crate) fn span(&self, range: Range) -> Span {
        let start: usize = self.offset(range.start);
        let end: usize = self.offset(range.end).max(start);
        Span::new(start as u32, (end - start) as u32)
    }

    /// Gets the byte offset of the `position`.
    ///
    /// # Note
    /// - The character of a position counts UTF-16 code units, as the protocol does by default.
    /// - A position past the end of its line is the end of the line.
    /// - A line past the last line is the end of the source.
    pub(crate) fn offset(&self, position: Position) -> usize {
        let Some((start, end)) = self.line_bounds(position.line) else {
            return self.source.len();
        };
        let mut units: usize = 0;
        for (offset, c) in self.source[start..end].char_indices() {
            if units >= position.character as usize {
                return start + offset;
            }
            units += c.len_utf16();
        }
        end
    }

    /// Gets the position of the byte `offset`.
    ///
    /// # Note
    /// - The character of a position counts UTF-16 code units, as the protocol does by default.
    /// - An offset past the end or inside a character is moved back to the nearest character.
    fn position(&self, offset: usize) -> Position {
        let mut offset: usize = offset.min(self.source.len());
        while !self.source.is_char_boundary(offset) {
            offset -= 1;
        }
        let line: usize = self
            .line_starts
            .partition_point(|start: &usize| *start <= offset)
            - 1;
        let character: usize = self.source[self.line_starts[line]..offset]
            .encode_utf16()
            .count();
        Position::new(line as u32, character as u32)
    }
}

impl LineIndex<'_> {
    //! Lines

    /// Gets the byte bounds of the `line` without its line ending.
    pub(crate) fn line_bounds(&self, line: u32) -> Option<(usize, usize)> {
        let start: usize = *self.line_starts.get(line as usize)?;
        let mut end: usize = self
            .line_starts
            .get(line as usize + 1)
            .map_or(self.source.len(), |next: &usize| next - 1);
        if end > start && self.source.as_bytes()[end - 1] == b'\r' {
            end -= 1;
        }
        Some((start, end))
    }

    /// Checks if the `line` ends with a newline.
    pub(crate) fn has_newline(&self, line: u32) -> bool {
        (line as usize + 1) < self.line_starts.len()
    }

    /// Gets the position right after the `line` and its line ending.
    pub(crate) fn after_line(&self, line: u32) -> Position {
        if self.has_newline(line) {
            Position::new(line + 1, 0)
        } else {
            self.position(self.source.len())
        }
    }

    /// Gets the line ending style used by the source.
    pub(crate) fn line_ending(&self) -> &'static str {
        if self.source.contains("\r\n") {
            "\r\n"
        } else {
            "\n"
        }
    }

    /// Gets the number of blank lines right after the `line`.
    pub(crate) fn blank_lines_after(&self, line: u32) -> u32 {
        self.source
            .lines()
            .skip(line as usize + 1)
            .take_while(|text: &&str| text.trim().is_empty())
            .count() as u32
    }
}
