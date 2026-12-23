use lsp_types::request::GotoDefinition;
use lsp_types::{
    GotoDefinitionParams, GotoDefinitionResponse, Location, TextDocumentPositionParams,
};
use proto_packet_test_lsp::{LspClient, position_of};

/// Gets the location of the declaration of the type at the `position`.
fn definition(client: &mut LspClient, position: TextDocumentPositionParams) -> Option<Location> {
    let params: GotoDefinitionParams = GotoDefinitionParams {
        text_document_position_params: position,
        work_done_progress_params: Default::default(),
        partial_result_params: Default::default(),
    };
    match client.request::<GotoDefinition>(params)? {
        GotoDefinitionResponse::Scalar(location) => Some(location),
        response => panic!("expected one location: {response:?}"),
    }
}

/// Gets the location of the `type_name` in its declaration in the `file`.
fn declaration(client: &LspClient, file: &str, type_name: &str) -> Location {
    let text: String = client.text(file);
    let start = position_of(text.as_str(), type_name, 0);
    let end = position_of(text.as_str(), type_name, type_name.len() as u32);
    Location::new(client.uri(file), lsp_types::Range::new(start, end))
}

#[test]
fn names() {
    let mut client: LspClient = LspClient::start();
    client.open("shapes.pps");
    let point: Location = declaration(&client, "points.pps", "Point");
    let color: Location = declaration(&client, "colors.pps", "Color");
    let test_cases: &[(&str, Option<&Location>)] = &[
        ("Point = 1", Some(&point)),
        ("points.Point = 3", Some(&point)),
        ("points.Point;", Some(&point)),
        ("Shade = 2", Some(&color)),
        ("Shade;", Some(&color)),
        ("u8 = 1", None),
    ];
    for (needle, expected) in test_cases {
        let position: TextDocumentPositionParams = client.at("shapes.pps", needle, 1);
        let found: Option<Location> = definition(&mut client, position);
        assert_eq!(found.as_ref(), *expected, "needle: {needle:?}");
    }
}

#[test]
fn declaration_name() {
    // the name of a declaration is its own declaration
    let mut client: LspClient = LspClient::start();
    client.open("points.pps");
    let position: TextDocumentPositionParams = client.at("points.pps", "Point", 1);
    let found: Option<Location> = definition(&mut client, position);
    assert_eq!(found, Some(declaration(&client, "points.pps", "Point")));
}

#[test]
fn sub_service() {
    // the service of a sub-service, in its import and in the sub-service
    let mut client: LspClient = LspClient::start();
    let text: &str = "import canvas.Canvas;\n\nservice Gallery {\n    wall: Canvas;\n}\n";
    client.open_with("colors.pps", text);
    let canvas: Location = declaration(&client, "canvas.pps", "Canvas");
    for needle in ["Canvas;\n\n", "Canvas;\n}"] {
        let position: TextDocumentPositionParams = client.at("colors.pps", needle, 1);
        let found: Option<Location> = definition(&mut client, position);
        assert_eq!(found.as_ref(), Some(&canvas), "needle: {needle:?}");
    }
}

#[test]
fn file_with_errors() {
    // a file that can't be parsed whole still has names
    let mut client: LspClient = LspClient::start();
    let text: String = client
        .text("shapes.pps")
        .replace("corner: points.Point = 3;", "corner");
    client.open_with("shapes.pps", text.as_str());
    let position: TextDocumentPositionParams = client.at("shapes.pps", "Point = 1", 1);
    let found: Option<Location> = definition(&mut client, position);
    assert_eq!(found, Some(declaration(&client, "points.pps", "Point")));
}

#[test]
fn half_typed_import() {
    // a half-typed import keeps the import after it
    let mut client: LspClient = LspClient::start();
    let text: String = client
        .text("shapes.pps")
        .replace("import points.Point;", "import\nimport points.Point;");
    client.open_with("shapes.pps", text.as_str());
    let position: TextDocumentPositionParams = client.at("shapes.pps", "Point = 1", 1);
    let found: Option<Location> = definition(&mut client, position);
    assert_eq!(found, Some(declaration(&client, "points.pps", "Point")));
}
