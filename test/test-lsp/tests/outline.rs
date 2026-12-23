use lsp_types::request::DocumentSymbolRequest;
use lsp_types::{
    DocumentSymbol, DocumentSymbolParams, DocumentSymbolResponse, Position, Range, SymbolKind,
    TextDocumentIdentifier,
};
use proto_packet_test_lsp::{LspClient, position_of};

/// Gets the outline of the `file`.
fn outline(client: &mut LspClient, file: &str) -> Vec<DocumentSymbol> {
    let params: DocumentSymbolParams = DocumentSymbolParams {
        text_document: TextDocumentIdentifier::new(client.uri(file)),
        work_done_progress_params: Default::default(),
        partial_result_params: Default::default(),
    };
    match client.request::<DocumentSymbolRequest>(params) {
        Some(DocumentSymbolResponse::Nested(symbols)) => symbols,
        response => panic!("expected nested symbols: {response:?}"),
    }
}

/// Gets the name, the kind and the detail of each of the `symbols`.
fn parts(symbols: &[DocumentSymbol]) -> Vec<(&str, SymbolKind, Option<&str>)> {
    symbols
        .iter()
        .map(|symbol: &DocumentSymbol| {
            (symbol.name.as_str(), symbol.kind, symbol.detail.as_deref())
        })
        .collect()
}

#[test]
fn types_and_members() {
    let mut client: LspClient = LspClient::start();
    client.open("shapes.pps");
    let symbols: Vec<DocumentSymbol> = outline(&mut client, "shapes.pps");
    assert_eq!(
        parts(&symbols),
        [
            ("Shape", SymbolKind::CLASS, None),
            ("Outline", SymbolKind::ENUM, None)
        ]
    );
    let fields: &[DocumentSymbol] = symbols[0].children.as_deref().expect("fields");
    assert_eq!(
        parts(fields),
        [
            ("center", SymbolKind::FIELD, Some("Point = 1")),
            ("color", SymbolKind::FIELD, Some("Shade = 2")),
            ("corner", SymbolKind::FIELD, Some("points.Point = 3")),
        ]
    );
    let cases: &[DocumentSymbol] = symbols[1].children.as_deref().expect("cases");
    assert_eq!(
        parts(cases),
        [
            ("Thin", SymbolKind::ENUM_MEMBER, Some("u8 = 1")),
            ("Thick", SymbolKind::ENUM_MEMBER, Some("u16 = 2")),
        ]
    );
}

#[test]
fn empty_cases() {
    // a case without a value has only its tag number
    let mut client: LspClient = LspClient::start();
    let text: String = client.text("shapes.pps").replace(
        "    Thick: u16 = 2;\n",
        "    Thick: u16 = 2;\n\n    // No outline.\n    None = 3;\n",
    );
    client.open_with("shapes.pps", text.as_str());
    let symbols: Vec<DocumentSymbol> = outline(&mut client, "shapes.pps");
    let cases: &[DocumentSymbol] = symbols[1].children.as_deref().expect("cases");
    assert_eq!(
        parts(cases),
        [
            ("Thin", SymbolKind::ENUM_MEMBER, Some("u8 = 1")),
            ("Thick", SymbolKind::ENUM_MEMBER, Some("u16 = 2")),
            ("None", SymbolKind::ENUM_MEMBER, Some("= 3")),
        ]
    );
}

#[test]
fn ranges() {
    // a type spans its comments to its closing brace, and it is selected by its name
    let mut client: LspClient = LspClient::start();
    client.open("shapes.pps");
    let symbols: Vec<DocumentSymbol> = outline(&mut client, "shapes.pps");
    let text: String = client.text("shapes.pps");
    let at = |needle: &str, ahead: u32| position_of(text.as_str(), needle, ahead);
    let (shape, outline): (&DocumentSymbol, &DocumentSymbol) = (&symbols[0], &symbols[1]);
    assert_eq!(
        shape.range,
        Range::new(at("// A shape.", 0), at("}\n\n// The outline", 1))
    );
    assert_eq!(
        shape.selection_range,
        Range::new(at("Shape {", 0), at("Shape {", 5))
    );
    let last_line: u32 = text.lines().count() as u32 - 1;
    assert_eq!(
        outline.range,
        Range::new(at("// The outline", 0), Position::new(last_line, 1))
    );

    // a member spans its name to its tag number, and it is selected by its name too
    let center: &DocumentSymbol = &shape.children.as_deref().expect("fields")[0];
    assert_eq!(
        center.range,
        Range::new(at("center:", 0), at("center: Point = 1", 17))
    );
    assert_eq!(
        center.selection_range,
        Range::new(at("center:", 0), at("center:", 6))
    );
}

#[test]
fn ranges_without_comments() {
    // a type without comments spans its keyword to its closing brace
    let mut client: LspClient = LspClient::start();
    let text: &str = "struct Point {\n    x: u8;\n}\n";
    client.open_with("points.pps", text);
    let symbols: Vec<DocumentSymbol> = outline(&mut client, "points.pps");
    assert_eq!(
        symbols[0].range,
        Range::new(position_of(text, "struct", 0), position_of(text, "}", 1))
    );
}

#[test]
fn services() {
    let mut client: LspClient = LspClient::start();
    client.open("canvas.pps");
    let symbols: Vec<DocumentSymbol> = outline(&mut client, "canvas.pps");
    assert_eq!(parts(&symbols), [("Canvas", SymbolKind::INTERFACE, None)]);
    let calls: &[DocumentSymbol] = symbols[0].children.as_deref().expect("calls");
    assert_eq!(
        parts(calls),
        [("draw", SymbolKind::METHOD, Some("Shape returns u8"))]
    );
}

#[test]
fn sub_services() {
    let mut client: LspClient = LspClient::start();
    client.open_with(
        "canvas.pps",
        "service Gallery {\n    size: u8 returns u8;\n    canvas: Canvas;\n}\n\nservice Canvas {}\n",
    );
    let symbols: Vec<DocumentSymbol> = outline(&mut client, "canvas.pps");
    let members: &[DocumentSymbol] = symbols[0].children.as_deref().expect("members");
    assert_eq!(
        parts(members),
        [
            ("size", SymbolKind::METHOD, Some("u8 returns u8")),
            ("canvas", SymbolKind::PROPERTY, Some("Canvas")),
        ]
    );
}
