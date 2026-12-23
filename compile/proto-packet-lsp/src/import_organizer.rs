use crate::{IndexedFile, LineIndex, ProjectIndex};
use lex::lexer::Span;
use lsp_types::{Position, Range, TextEdit};
use proto_packet_compile::Finding;
use proto_packet_link::LinkWarning;
use proto_packet_parse::ImportTree;
use std::collections::BTreeSet;
use std::path::Path;

/// An organizer of the imports of a schema file, which removes the unused imports and sorts the
/// rest.
#[derive(Copy, Clone, Debug)]
pub(crate) struct ImportOrganizer<'a> {
    index: &'a ProjectIndex,
    warnings: &'a [LinkWarning],
}

impl<'a> ImportOrganizer<'a> {
    //! Construction

    /// Creates a new [ImportOrganizer] of the schema files of the project of the `index`.
    ///
    /// # Note
    /// - The `warnings` are of the schema file that is organized, from the last check.
    pub(crate) const fn new(index: &'a ProjectIndex, warnings: &'a [LinkWarning]) -> Self {
        Self { index, warnings }
    }
}

impl ImportOrganizer<'_> {
    //! Organize

    /// Gets the edit that organizes the imports of the schema file at the `path`.
    ///
    /// The unused imports are removed, and the rest are sorted by name, each on its own line.
    ///
    /// # Note
    /// - There is no edit when the imports are organized already.
    /// - There is no edit when they can't be moved. (see [Self::import_lines])
    pub(crate) fn organize(&self, path: &Path) -> Option<TextEdit> {
        let file: &IndexedFile = self.index.file(path)?;
        let lines: LineIndex<'_> = LineIndex::new(file.source());
        let (first, last): (u32, u32) = self.import_lines(file, &lines)?;
        let kept: Vec<&str> = self.kept_imports(file);
        let eol: &str = lines.line_ending();
        let (range, organized): (Range, String) = if kept.is_empty() {
            let end_line: u32 = last + lines.blank_lines_after(last);
            (
                Range::new(Position::new(first, 0), lines.after_line(end_line)),
                String::default(),
            )
        } else {
            let organized: String = if lines.has_newline(last) {
                kept.iter()
                    .map(|line: &&str| format!("{line}{eol}"))
                    .collect()
            } else {
                kept.join(eol)
            };
            (
                Range::new(Position::new(first, 0), lines.after_line(last)),
                organized,
            )
        };
        let start_offset: usize = lines.offset(range.start);
        let end_offset: usize = lines.offset(range.end);
        if organized == file.source()[start_offset..end_offset] {
            return None;
        }
        Some(TextEdit::new(range, organized))
    }

    /// Gets the first and the last line of the imports of the `file`, with its `lines`.
    ///
    /// # Note
    /// - There are none when an import spans multiple lines or shares a line with other code.
    /// - Neither are there when a comment is on its own line between them.
    fn import_lines(&self, file: &IndexedFile, lines: &LineIndex<'_>) -> Option<(u32, u32)> {
        let source: &str = file.source();
        let imports: &[ImportTree] = file.tree().imports.as_slice();
        let mut import_lines: BTreeSet<u32> = BTreeSet::default();
        for import in imports {
            let range: Range = lines.range(import.span);
            if range.start.line != range.end.line {
                return None;
            }
            let (line_start, line_end): (usize, usize) = lines.line_bounds(range.start.line)?;
            if !source[line_start..import.span.offset() as usize]
                .trim()
                .is_empty()
                || !source[import.span.end() as usize..line_end]
                    .trim()
                    .is_empty()
            {
                return None;
            }
            if !import_lines.insert(range.start.line) {
                return None;
            }
        }
        let first: u32 = *import_lines.first()?;
        let last: u32 = *import_lines.last()?;
        for line in first..=last {
            if !import_lines.contains(&line) {
                let (line_start, line_end): (usize, usize) = lines.line_bounds(line)?;
                if !source[line_start..line_end].trim().is_empty() {
                    return None;
                }
            }
        }
        Some((first, last))
    }

    /// Gets the text of each import of the `file` that is used, sorted by name without repeats.
    fn kept_imports<'f>(&self, file: &'f IndexedFile) -> Vec<&'f str> {
        let source: &'f str = file.source();
        let unused: Vec<Span> = self
            .warnings
            .iter()
            .filter(|warning: &&LinkWarning| matches!(warning, LinkWarning::UnusedImport { .. }))
            .filter_map(|warning: &LinkWarning| warning.span_in(source))
            .collect();
        let mut kept: Vec<(String, &'f str)> = file
            .tree()
            .imports
            .iter()
            .filter(|import: &&ImportTree| !unused.contains(&import.name.span()))
            .map(|import: &ImportTree| {
                (import.name.to_text(source), import.span.text(source).trim())
            })
            .collect();
        kept.sort();
        kept.dedup_by(|a: &mut (String, &str), b: &mut (String, &str)| a.1 == b.1);
        kept.into_iter()
            .map(|(_, line): (String, &str)| line)
            .collect()
    }
}
