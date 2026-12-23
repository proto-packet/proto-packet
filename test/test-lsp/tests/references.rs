use lsp_types::request::References;
use lsp_types::{Location, ReferenceContext, ReferenceParams};
use proto_packet_test_lsp::{LspClient, range_text};

/// Gets each reference of the type at the `needle` in the `file`.
///
/// Each is its file, the text of its line and the name that it is.
fn references(
    client: &mut LspClient,
    file: &str,
    needle: &str,
    is_declaration_included: bool,
) -> Vec<(String, String, String)> {
    let params: ReferenceParams = ReferenceParams {
        text_document_position: client.at(file, needle, 1),
        work_done_progress_params: Default::default(),
        partial_result_params: Default::default(),
        context: ReferenceContext {
            include_declaration: is_declaration_included,
        },
    };
    let locations: Vec<Location> = client.request::<References>(params).expect("locations");
    let mut found: Vec<(String, String, String)> = locations
        .iter()
        .map(|location: &Location| {
            let file: String = client.file_of(&location.uri);
            let text: String = client.text(file.as_str());
            let line: &str = text
                .lines()
                .nth(location.range.start.line as usize)
                .expect("a line");
            let name: &str = range_text(text.as_str(), location.range);
            (file, line.trim().to_string(), name.to_string())
        })
        .collect();
    found.sort();
    found
}

/// Gets the `references` as owned strings.
fn owned(references: &[(&str, &str, &str)]) -> Vec<(String, String, String)> {
    references
        .iter()
        .map(|(file, line, name): &(&str, &str, &str)| {
            (file.to_string(), line.to_string(), name.to_string())
        })
        .collect()
}

#[test]
fn from_declaration() {
    let mut client: LspClient = LspClient::start();
    client.open("points.pps");
    client.open("shapes.pps");
    let found: Vec<(String, String, String)> = references(&mut client, "points.pps", "Point", true);
    let expected: &[(&str, &str, &str)] = &[
        ("points.pps", "struct Point {", "Point"),
        ("shapes.pps", "center: Point = 1;", "Point"),
        ("shapes.pps", "corner: points.Point = 3;", "points.Point"),
        ("shapes.pps", "import points.Point;", "points.Point"),
    ];
    assert_eq!(found, owned(expected));
}

#[test]
fn without_declaration() {
    let mut client: LspClient = LspClient::start();
    client.open("shapes.pps");
    let found: Vec<(String, String, String)> =
        references(&mut client, "shapes.pps", "Point = 1", false);
    let expected: &[(&str, &str, &str)] = &[
        ("shapes.pps", "center: Point = 1;", "Point"),
        ("shapes.pps", "corner: points.Point = 3;", "points.Point"),
        ("shapes.pps", "import points.Point;", "points.Point"),
    ];
    assert_eq!(found, owned(expected));
}

#[test]
fn through_alias() {
    // the names that use an alias name its type
    let mut client: LspClient = LspClient::start();
    client.open("shapes.pps");
    let found: Vec<(String, String, String)> =
        references(&mut client, "shapes.pps", "Shade = 2", true);
    let expected: &[(&str, &str, &str)] = &[
        ("colors.pps", "enum Color {", "Color"),
        ("shapes.pps", "color: Shade = 2;", "Shade"),
        (
            "shapes.pps",
            "import colors.Color as Shade;",
            "colors.Color",
        ),
    ];
    assert_eq!(found, owned(expected));
}
