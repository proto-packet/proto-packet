use lsp_types::request::References;
use lsp_types::{Location, ReferenceContext, ReferenceParams};
use proto_packet_test_lsp::LspClient;

/// Gets each reference of the type at the `needle` in the `file`: its file & the text of its line.
fn references(
    client: &mut LspClient,
    file: &str,
    needle: &str,
    is_declaration_included: bool,
) -> Vec<(String, String)> {
    let params: ReferenceParams = ReferenceParams {
        text_document_position: client.at(file, needle, 1),
        work_done_progress_params: Default::default(),
        partial_result_params: Default::default(),
        context: ReferenceContext {
            include_declaration: is_declaration_included,
        },
    };
    let locations: Vec<Location> = client.request::<References>(params).expect("locations");
    let mut found: Vec<(String, String)> = locations
        .iter()
        .map(|location: &Location| {
            let file: &str = location
                .uri
                .as_str()
                .rsplit_once("/project/")
                .expect("a file")
                .1;
            let text: String = client.text(file);
            let line: &str = text
                .lines()
                .nth(location.range.start.line as usize)
                .expect("a line");
            (file.to_string(), line.trim().to_string())
        })
        .collect();
    found.sort();
    found
}

/// Gets the `references` as owned strings.
fn owned(references: &[(&str, &str)]) -> Vec<(String, String)> {
    references
        .iter()
        .map(|(file, line): &(&str, &str)| (file.to_string(), line.to_string()))
        .collect()
}

#[test]
fn from_declaration() {
    let mut client: LspClient = LspClient::start();
    client.open("points.pps");
    client.open("shapes.pps");
    let found: Vec<(String, String)> = references(&mut client, "points.pps", "Point", true);
    let expected: &[(&str, &str)] = &[
        ("points.pps", "struct Point {"),
        ("shapes.pps", "center: Point = 1;"),
        ("shapes.pps", "corner: points.Point = 3;"),
        ("shapes.pps", "import points.Point;"),
    ];
    assert_eq!(found, owned(expected));
}

#[test]
fn without_declaration() {
    let mut client: LspClient = LspClient::start();
    client.open("shapes.pps");
    let found: Vec<(String, String)> = references(&mut client, "shapes.pps", "Point = 1", false);
    let expected: &[(&str, &str)] = &[
        ("shapes.pps", "center: Point = 1;"),
        ("shapes.pps", "corner: points.Point = 3;"),
        ("shapes.pps", "import points.Point;"),
    ];
    assert_eq!(found, owned(expected));
}

#[test]
fn through_alias() {
    // the names that use an alias name its type
    let mut client: LspClient = LspClient::start();
    client.open("shapes.pps");
    let found: Vec<(String, String)> = references(&mut client, "shapes.pps", "Shade = 2", true);
    let expected: &[(&str, &str)] = &[
        ("colors.pps", "enum Color {"),
        ("shapes.pps", "color: Shade = 2;"),
        ("shapes.pps", "import colors.Color as Shade;"),
    ];
    assert_eq!(found, owned(expected));
}
