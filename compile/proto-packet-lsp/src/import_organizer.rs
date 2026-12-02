use crate::{IndexedFile, LineIndex, ProjectIndex};
use lex::lexer::Span;
use lsp_types::{Position, Range, TextEdit};
use proto_packet_compile::Finding;
use proto_packet_link::LinkWarning;
use proto_packet_parse::ImportTree;
use std::collections::BTreeSet;
use std::path::Path;

/// An organizer of the imports of a schema file, which removes the unused imports & sorts the rest.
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
    /// The unused imports are removed, & the rest are sorted by name, each on its own line.
    ///
    /// # Note
    /// - There is no edit when the imports are organized already.
    /// - There is no edit when they can't be moved. (see [Self::import_lines])
    pub(crate) fn organize(&self, path: &Path) -> Option<TextEdit> {
        let file: &IndexedFile = self.index.file(path)?;
        let lines: LineIndex<'_> = LineIndex::new(file.source());
        let (first, last): (u32, u32) = self.import_lines(file, &lines)?;
        let kept: Vec<&str> = self.kept_imports(file, &lines);
        let organized: String = kept.iter().map(|line: &&str| format!("{line}\n")).collect();
        let current: String = file
            .source()
            .lines()
            .skip(first as usize)
            .take((last - first + 1) as usize)
            .map(|line: &str| format!("{line}\n"))
            .collect();
        if organized == current {
            return None;
        }
        let end: u32 = match kept.is_empty() {
            true => last + 1 + lines.blank_lines_after(last),
            false => last + 1,
        };
        let range: Range = Range::new(Position::new(first, 0), Position::new(end, 0));
        Some(TextEdit::new(range, organized))
    }

    /// Gets the first & the last line of the imports of the `file`, with its `lines`.
    ///
    /// # Note
    /// - There are none when two imports are on a line, since they can't be moved apart.
    /// - Neither are there when a comment is on its own line between them.
    fn import_lines(&self, file: &IndexedFile, lines: &LineIndex<'_>) -> Option<(u32, u32)> {
        let imports: &[ImportTree] = file.tree().imports.as_slice();
        let line_of = |import: &ImportTree| lines.range(import.name.span()).start.line;
        let (first, last): (u32, u32) = (line_of(imports.first()?), line_of(imports.last()?));
        let import_lines: BTreeSet<u32> = imports.iter().map(line_of).collect();
        let has_comment: bool = file
            .source()
            .lines()
            .skip(first as usize)
            .take((last - first + 1) as usize)
            .any(|line: &str| line.trim_start().starts_with("//"));
        if import_lines.len() != imports.len() || has_comment {
            return None;
        }
        Some((first, last))
    }

    /// Gets the line of each import of the `file` that is used, sorted by name without repeats.
    fn kept_imports<'f>(&self, file: &'f IndexedFile, lines: &LineIndex<'_>) -> Vec<&'f str> {
        let source: &'f str = file.source();
        let line_of = |import: &ImportTree| lines.range(import.name.span()).start.line;
        let unused: Vec<u32> = self
            .warnings
            .iter()
            .filter(|warning: &&LinkWarning| matches!(warning, LinkWarning::UnusedImport { .. }))
            .filter_map(|warning: &LinkWarning| warning.span_in(source))
            .map(|span: Span| lines.range(span).start.line)
            .collect();
        let text: Vec<&'f str> = source.lines().collect();
        let mut kept: Vec<(String, &'f str)> = file
            .tree()
            .imports
            .iter()
            .filter(|import: &&ImportTree| !unused.contains(&line_of(import)))
            .map(|import: &ImportTree| {
                (
                    import.name.to_text(source),
                    text[line_of(import) as usize].trim(),
                )
            })
            .collect();
        kept.sort();
        kept.dedup_by(|a: &mut (String, &str), b: &mut (String, &str)| a.1 == b.1);
        kept.into_iter()
            .map(|(_, line): (String, &str)| line)
            .collect()
    }
}
