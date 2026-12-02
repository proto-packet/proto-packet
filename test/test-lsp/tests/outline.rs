use lsp_types::request::DocumentSymbolRequest;
use lsp_types::{
    DocumentSymbol, DocumentSymbolParams, DocumentSymbolResponse, SymbolKind,
    TextDocumentIdentifier,
};
use proto_packet_test_lsp::LspClient;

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

/// Gets the name, the kind & the detail of each of the `symbols`.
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
    // a type spans its comments to its closing brace
    let mut client: LspClient = LspClient::start();
    client.open("shapes.pps");
    let symbols: Vec<DocumentSymbol> = outline(&mut client, "shapes.pps");
    let text: String = client.text("shapes.pps");
    let lines: Vec<&str> = text.lines().collect();
    let shape: &DocumentSymbol = &symbols[0];
    assert_eq!(lines[shape.range.start.line as usize], "// A shape.");
    assert_eq!(lines[shape.range.end.line as usize], "}");
    assert_eq!(
        lines[shape.selection_range.start.line as usize],
        "message Shape {"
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
