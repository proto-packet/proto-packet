use lsp_types::request::{PrepareRenameRequest, Rename};
use lsp_types::{
    DocumentChanges, OneOf, PrepareRenameResponse, RenameParams, TextDocumentEdit, TextEdit,
    WorkspaceEdit,
};
use proto_packet_test_lsp::{LspClient, apply_edits};
use std::collections::BTreeMap;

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
    let Some(DocumentChanges::Edits(changes)) = edit.document_changes else {
        panic!("expected document edits");
    };
    changes
        .iter()
        .map(|change: &TextDocumentEdit| {
            let file: &str = change
                .text_document
                .uri
                .as_str()
                .rsplit_once("/project/")
                .expect("a file")
                .1;
            let edits: Vec<TextEdit> = change
                .edits
                .iter()
                .map(|edit: &OneOf<TextEdit, _>| match edit {
                    OneOf::Left(edit) => edit.clone(),
                    OneOf::Right(edit) => edit.text_edit.clone(),
                })
                .collect();
            let text: String = apply_edits(client.text(file).as_str(), &edits);
            (file.to_string(), text)
        })
        .collect()
}

#[test]
fn type_in_project() {
    // the declaration, the import, & the local & the qualified names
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
    // the alias & the names that use it stay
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
    let test_cases: &[(&str, &str, &str, &str)] = &[
        ("shapes.pps", "center:", "middle", "middle: Point = 1;"),
        ("colors.pps", "Red =", "Crimson", "Crimson = 1;"),
        ("shapes.pps", "Thin:", "Narrow", "Narrow: u8 = 1;"),
        ("canvas.pps", "draw:", "paint", "paint: Shape returns u8;"),
    ];
    for (file, needle, new_name, line) in test_cases {
        client.open(file);
        let renamed: BTreeMap<String, String> = rename(&mut client, file, needle, new_name);
        assert_eq!(renamed.len(), 1, "needle: {needle:?}");
        assert!(renamed[*file].contains(line), "needle: {needle:?}");
    }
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
        let error: String = client.request_error::<Rename>(params(&client, file, needle, new_name));
        assert!(
            error.contains(message),
            "needle: {needle:?}, error: {error}"
        );
    }
}

#[test]
fn prepare() {
    // the range of the name a rename replaces, & none where nothing can be renamed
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
            let line: &str = text.lines().nth(range.start.line as usize).expect("a line");
            line[range.start.character as usize..range.end.character as usize].to_string()
        });
        assert_eq!(found.as_deref(), *expected, "needle: {needle:?}");
    }
}
