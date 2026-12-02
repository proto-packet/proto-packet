use lsp_types::{Position, TextEdit};

/// Gets the position of the start of the `needle` in the `text`, plus the `ahead` chars.
///
/// # Panics
/// Panics if the `text` doesn't have the `needle`.
#[must_use]
pub fn position_of(text: &str, needle: &str, ahead: u32) -> Position {
    let offset: usize = text
        .find(needle)
        .unwrap_or_else(|| panic!("no `{needle}` in:\n{text}"));
    let before: &str = &text[..offset];
    let line: u32 = before.matches('\n').count() as u32;
    let column: usize = before
        .rfind('\n')
        .map_or(offset, |newline: usize| offset - newline - 1);
    Position::new(line, column as u32 + ahead)
}

/// Gets the `text` with the `edits`.
///
/// # Note
/// - The edits don't overlap, as the language server sends them, & are applied from the last.
/// - The text is ASCII, so a column is a byte.
#[must_use]
pub fn apply_edits(text: &str, edits: &[TextEdit]) -> String {
    let offset = |position: Position| -> usize {
        let line: usize = text
            .split_inclusive('\n')
            .take(position.line as usize)
            .map(str::len)
            .sum();
        line + position.character as usize
    };
    let mut edits: Vec<&TextEdit> = edits.iter().collect();
    edits.sort_by_key(|edit: &&TextEdit| (edit.range.start.line, edit.range.start.character));
    let mut text: String = text.to_string();
    for edit in edits.into_iter().rev() {
        let (start, end): (usize, usize) = (offset(edit.range.start), offset(edit.range.end));
        text.replace_range(start..end, edit.new_text.as_str());
    }
    text
}
