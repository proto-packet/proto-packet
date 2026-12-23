use lsp_types::request::DocumentHighlightRequest;
use lsp_types::{DocumentHighlight, DocumentHighlightKind, DocumentHighlightParams};
use proto_packet_test_lsp::{LspClient, range_text};

/// Gets the highlights of the name at the `needle` in the `file`.
///
/// Each is the text of its line, the name that it is, and whether it is a write.
fn highlights(
    client: &mut LspClient,
    file: &str,
    needle: &str,
) -> Option<Vec<(String, String, bool)>> {
    let params: DocumentHighlightParams = DocumentHighlightParams {
        text_document_position_params: client.at(file, needle, 1),
        work_done_progress_params: Default::default(),
        partial_result_params: Default::default(),
    };
    let found: Vec<DocumentHighlight> = client.request::<DocumentHighlightRequest>(params)?;
    let text: String = client.text(file);
    let highlights: Vec<(String, String, bool)> = found
        .iter()
        .map(|highlight: &DocumentHighlight| {
            let line: &str = text
                .lines()
                .nth(highlight.range.start.line as usize)
                .expect("a line");
            let name: &str = range_text(text.as_str(), highlight.range);
            let is_write: bool = highlight.kind == Some(DocumentHighlightKind::WRITE);
            (line.trim().to_string(), name.to_string(), is_write)
        })
        .collect();
    Some(highlights)
}

/// Gets the `highlights` as owned strings.
fn owned(highlights: &[(&str, &str, bool)]) -> Vec<(String, String, bool)> {
    highlights
        .iter()
        .map(|(line, name, is_write): &(&str, &str, bool)| {
            (line.to_string(), name.to_string(), *is_write)
        })
        .collect()
}

#[test]
fn types() {
    // the names of a type in the file, from any of them
    let mut client: LspClient = LspClient::start();
    client.open("shapes.pps");
    let expected: Vec<(String, String, bool)> = owned(&[
        ("import points.Point;", "points.Point", false),
        ("center: Point = 1;", "Point", false),
        ("corner: points.Point = 3;", "points.Point", false),
    ]);
    for needle in ["Point;", "Point = 1", "points.Point = 3"] {
        let found: Option<Vec<(String, String, bool)>> =
            highlights(&mut client, "shapes.pps", needle);
        assert_eq!(found.as_ref(), Some(&expected), "needle: {needle:?}");
    }

    // a name by an alias
    let found: Option<Vec<(String, String, bool)>> =
        highlights(&mut client, "shapes.pps", "Shade = 2");
    let expected: Vec<(String, String, bool)> = owned(&[
        ("import colors.Color as Shade;", "colors.Color", false),
        ("color: Shade = 2;", "Shade", false),
    ]);
    assert_eq!(found, Some(expected));
}

#[test]
fn declarations() {
    // a declaration is a write
    let mut client: LspClient = LspClient::start();
    let text: &str =
        "struct Point {\n    x: u8;\n}\n\nstruct Line {\n    start: Point;\n    end: Point;\n}\n";
    client.open_with("points.pps", text);
    let found: Option<Vec<(String, String, bool)>> =
        highlights(&mut client, "points.pps", "Point;");
    let expected: Vec<(String, String, bool)> = owned(&[
        ("struct Point {", "Point", true),
        ("start: Point;", "Point", false),
        ("end: Point;", "Point", false),
    ]);
    assert_eq!(found, Some(expected));
}

#[test]
fn built_in_types() {
    // a built-in type is each name of it in the file
    let mut client: LspClient = LspClient::start();
    let text: &str = "struct Point {\n    x: u8;\n    y: u8;\n    z: u16;\n}\n";
    client.open_with("points.pps", text);
    let found: Option<Vec<(String, String, bool)>> = highlights(&mut client, "points.pps", "u8;");
    let expected: Vec<(String, String, bool)> =
        owned(&[("x: u8;", "u8", false), ("y: u8;", "u8", false)]);
    assert_eq!(found, Some(expected));
}

#[test]
fn other_names() {
    // a member, a keyword and a comment have no highlights
    let mut client: LspClient = LspClient::start();
    client.open("shapes.pps");
    for needle in ["center:", "message", "A shape"] {
        assert_eq!(
            highlights(&mut client, "shapes.pps", needle),
            None,
            "needle: {needle:?}"
        );
    }
}
