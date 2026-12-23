use lsp_types::{Position, Range, TextEdit};

/// Gets the position of the start of the `needle` in the `text`, plus the `ahead` chars.
///
/// # Note
/// - The character of a position counts UTF-16 code units, as the protocol does by default.
///
/// # Panics
/// Panics if the `text` doesn't have the `needle`.
#[must_use]
pub fn position_of(text: &str, needle: &str, ahead: u32) -> Position {
    let offset: usize = text
        .find(needle)
        .unwrap_or_else(|| panic!("no `{needle}` in:\n{text}"));
    let end: usize = text[offset..]
        .char_indices()
        .nth(ahead as usize)
        .map_or(text.len(), |(index, _): (usize, char)| offset + index);
    let line_start: usize = text[..end]
        .rfind('\n')
        .map_or(0, |newline: usize| newline + 1);
    let line: usize = text[..end].matches('\n').count();
    let character: usize = text[line_start..end].encode_utf16().count();
    Position::new(line as u32, character as u32)
}

/// Gets the byte offset of the `position` in the `text`.
///
/// # Panics
/// Panics if the `text` doesn't have the `position`.
#[must_use]
pub fn offset_of(text: &str, position: Position) -> usize {
    let line_start: usize = text
        .split_inclusive('\n')
        .take(position.line as usize)
        .map(str::len)
        .sum();
    let line: &str = text[line_start..].split('\n').next().unwrap_or_default();
    let mut units: u32 = 0;
    for (index, c) in line.char_indices() {
        if units == position.character {
            return line_start + index;
        }
        units += c.len_utf16() as u32;
    }
    assert_eq!(units, position.character, "no {position:?} in:\n{text}");
    line_start + line.len()
}

/// Gets the part of the `text` in the `range`.
///
/// # Panics
/// Panics if the `text` doesn't have the `range`.
#[must_use]
pub fn range_text(text: &str, range: Range) -> &str {
    &text[offset_of(text, range.start)..offset_of(text, range.end)]
}

/// Gets the `text` with the `edits`.
///
/// # Note
/// - The edits don't overlap, as the language server sends them, and are applied from the last.
///
/// # Panics
/// Panics if the `text` doesn't have the range of an edit.
#[must_use]
pub fn apply_edits(text: &str, edits: &[TextEdit]) -> String {
    let mut edits: Vec<&TextEdit> = edits.iter().collect();
    edits.sort_by_key(|edit: &&TextEdit| (edit.range.start.line, edit.range.start.character));
    let mut edited: String = text.to_string();
    for edit in edits.into_iter().rev() {
        let start: usize = offset_of(text, edit.range.start);
        let end: usize = offset_of(text, edit.range.end);
        edited.replace_range(start..end, edit.new_text.as_str());
    }
    edited
}
