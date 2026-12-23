use lsp_types::request::{PrepareRenameRequest, Rename};
use lsp_types::{PrepareRenameResponse, RenameParams, WorkspaceEdit};
use proto_packet_test_lsp::{LspClient, range_text};
use std::collections::BTreeMap;

/// The code of the error of a request that failed.
const REQUEST_FAILED: i64 = -32803;

/// Gets the params that rename what is at the `needle` in the `file` to the `new_name`.
fn params(client: &LspClient, file: &str, needle: &str, new_name: &str) -> RenameParams {
    RenameParams {
        text_document_position: client.at(file, needle, 1),
        new_name: new_name.to_string(),
        work_done_progress_params: Default::default(),
    }
}

/// Renames what is at the `needle` in the `file` to the `new_name`.
///
/// Returns the text of each file it changes.
fn rename(
    client: &mut LspClient,
    file: &str,
    needle: &str,
    new_name: &str,
) -> BTreeMap<String, String> {
    let edit: WorkspaceEdit = client
        .request::<Rename>(params(client, file, needle, new_name))
        .expect("an edit");
    client.edited(&edit)
}

#[test]
fn type_in_project() {
    // the declaration, the import, and the local and the qualified names
    let mut client: LspClient = LspClient::start();
    client.open("shapes.pps");
    let renamed: BTreeMap<String, String> = rename(&mut client, "shapes.pps", "Point = 1", "Spot");
    let points: String = client
        .text("points.pps")
        .replace("struct Point", "struct Spot");
    let shapes: String = client.text("shapes.pps").replace("Point", "Spot");
    let expected: BTreeMap<String, String> = BTreeMap::from([
        ("points.pps".to_string(), points),
        ("shapes.pps".to_string(), shapes),
    ]);
    assert_eq!(renamed, expected);
}

#[test]
fn type_with_alias() {
    // the alias and the names that use it stay
    let mut client: LspClient = LspClient::start();
    client.open("colors.pps");
    client.open("shapes.pps");
    let renamed: BTreeMap<String, String> = rename(&mut client, "colors.pps", "Color", "Hue");
    let colors: String = client.text("colors.pps").replace("enum Color", "enum Hue");
    let shapes: String = client
        .text("shapes.pps")
        .replace("colors.Color as", "colors.Hue as");
    let expected: BTreeMap<String, String> = BTreeMap::from([
        ("colors.pps".to_string(), colors),
        ("shapes.pps".to_string(), shapes),
    ]);
    assert_eq!(renamed, expected);
}

#[test]
fn members() {
    // a field, a case or a call is renamed where it is declared
    let mut client: LspClient = LspClient::start();
    client.open("shapes.pps");
    client.open("colors.pps");
    client.open("canvas.pps");
    let test_cases: &[(&str, &str, &str, &str)] = &[
        ("shapes.pps", "center:", "middle", "middle:"),
        ("colors.pps", "Red =", "Crimson", "Crimson ="),
        ("shapes.pps", "Thin:", "Narrow", "Narrow:"),
        ("canvas.pps", "draw:", "paint", "paint:"),
    ];
    for (file, needle, new_name, renamed_needle) in test_cases {
        let renamed: BTreeMap<String, String> = rename(&mut client, file, needle, new_name);
        let text: String = client.text(file).replace(needle, renamed_needle);
        let expected: BTreeMap<String, String> = BTreeMap::from([(file.to_string(), text)]);
        assert_eq!(renamed, expected, "needle: {needle:?}");
    }
}

#[test]
fn sub_services() {
    // a sub-service is renamed where it is declared, and its service is renamed like any type
    let mut client: LspClient = LspClient::start();
    let text: &str = "service Gallery {\n    size: u8 returns u8;\n    canvas: Canvas;\n}\n\nservice Canvas {}\n";
    client.open_with("canvas.pps", text);
    let renamed: BTreeMap<String, String> = rename(&mut client, "canvas.pps", "canvas:", "wall");
    let expected: String = text.replace("canvas:", "wall:");
    assert_eq!(
        renamed,
        BTreeMap::from([("canvas.pps".to_string(), expected)])
    );
    let renamed: BTreeMap<String, String> = rename(&mut client, "canvas.pps", "Canvas;", "Wall");
    let expected: String = text.replace("Canvas", "Wall");
    assert_eq!(
        renamed,
        BTreeMap::from([("canvas.pps".to_string(), expected)])
    );
    let (_, error): (i64, String) =
        client.request_error::<Rename>(params(&client, "canvas.pps", "canvas:", "size"));
    assert!(
        error.contains("`size` already names a call or a sub-service of `Gallery`"),
        "{error}"
    );
}

#[test]
fn errors() {
    let mut client: LspClient = LspClient::start();
    client.open("shapes.pps");
    client.open("points.pps");
    client.open("colors.pps");
    let test_cases: &[(&str, &str, &str, &str)] = &[
        (
            "colors.pps",
            "Red =",
            "Blue",
            "`Blue` is reserved in `Color`",
        ),
        (
            "points.pps",
            "Point",
            "lower",
            "type names must start with an uppercase letter",
        ),
        (
            "shapes.pps",
            "Point = 1",
            "Shape",
            "`Shape` already names a type",
        ),
        (
            "shapes.pps",
            "center:",
            "color",
            "`color` already names a field of `Shape`",
        ),
        (
            "shapes.pps",
            "center:",
            "Bad",
            "field names must start with a lowercase letter",
        ),
    ];
    for (file, needle, new_name, message) in test_cases {
        let (code, error): (i64, String) =
            client.request_error::<Rename>(params(&client, file, needle, new_name));
        assert_eq!(code, REQUEST_FAILED, "needle: {needle:?}");
        assert!(
            error.contains(message),
            "needle: {needle:?}, error: {error}"
        );
    }
}

#[test]
fn prepare() {
    // the range of the name a rename replaces, and none where nothing can be renamed
    let mut client: LspClient = LspClient::start();
    client.open("shapes.pps");
    let test_cases: &[(&str, Option<&str>)] = &[
        ("Point = 1", Some("Point")),
        ("points.Point = 3", Some("Point")),
        ("center:", Some("center")),
        ("Shade = 2", None),
        ("u8 = 1", None),
    ];
    let text: String = client.text("shapes.pps");
    for (needle, expected) in test_cases {
        let response: Option<PrepareRenameResponse> =
            client.request::<PrepareRenameRequest>(client.at("shapes.pps", needle, 1));
        let found: Option<String> = response.map(|response: PrepareRenameResponse| {
            let PrepareRenameResponse::Range(range) = response else {
                panic!("expected a range");
            };
            range_text(text.as_str(), range).to_string()
        });
        assert_eq!(found.as_deref(), *expected, "needle: {needle:?}");
    }
}
