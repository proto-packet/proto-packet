use lsp_types::request::FoldingRangeRequest;
use lsp_types::{
    ClientCapabilities, FoldingRange, FoldingRangeClientCapabilities, FoldingRangeKind,
    FoldingRangeParams, TextDocumentClientCapabilities, TextDocumentIdentifier,
};
use proto_packet_test_lsp::LspClient;

/// A folding range: its start line and character, its end line and character, and its kind.
type Fold = (u32, Option<u32>, u32, Option<u32>, FoldingRangeKind);

/// Gets the folding ranges of the open `file`.
fn folds(client: &mut LspClient, file: &str) -> Vec<Fold> {
    let params: FoldingRangeParams = FoldingRangeParams {
        text_document: TextDocumentIdentifier::new(client.uri(file)),
        work_done_progress_params: Default::default(),
        partial_result_params: Default::default(),
    };
    let ranges: Vec<FoldingRange> = client
        .request::<FoldingRangeRequest>(params)
        .expect("folding ranges");
    ranges
        .into_iter()
        .map(|range: FoldingRange| {
            let kind: FoldingRangeKind = range.kind.expect("a kind");
            let (start, end): (u32, u32) = (range.start_line, range.end_line);
            (start, range.start_character, end, range.end_character, kind)
        })
        .collect()
}

/// Gets the capabilities of a client that only folds whole lines.
fn line_folding_only() -> ClientCapabilities {
    ClientCapabilities {
        text_document: Some(TextDocumentClientCapabilities {
            folding_range: Some(FoldingRangeClientCapabilities {
                line_folding_only: Some(true),
                ..FoldingRangeClientCapabilities::default()
            }),
            ..TextDocumentClientCapabilities::default()
        }),
        ..ClientCapabilities::default()
    }
}

#[test]
fn bodies_and_imports() {
    // a body folds inside its braces, and the imports fold to the first
    let mut client: LspClient = LspClient::start();
    client.open("shapes.pps");
    let expected: Vec<Fold> = vec![
        (0, None, 1, None, FoldingRangeKind::Imports),
        (4, Some(15), 14, Some(0), FoldingRangeKind::Region),
        (17, Some(17), 24, Some(0), FoldingRangeKind::Region),
    ];
    assert_eq!(folds(&mut client, "shapes.pps"), expected);
}

#[test]
fn comments() {
    // a run of comments on lines of their own folds to its first line
    let mut client: LspClient = LspClient::start();
    let text: &str = "// A point.\n// Two lines.\nstruct Point {\n    x: u8; // the x\n    // the y\n    y: u8;\n    z: u8 { config rust.name = \"w\"; }\n}\n";
    client.open_with("points.pps", text);
    let expected: Vec<Fold> = vec![
        (0, None, 1, None, FoldingRangeKind::Comment),
        (2, Some(14), 7, Some(0), FoldingRangeKind::Region),
    ];
    assert_eq!(folds(&mut client, "points.pps"), expected);
}

#[test]
fn whole_lines() {
    // a client that folds whole lines keeps the line of a `}`
    let mut client: LspClient = LspClient::start_with(LspClient::project(), line_folding_only());
    client.open("shapes.pps");
    let expected: Vec<Fold> = vec![
        (0, None, 1, None, FoldingRangeKind::Imports),
        (4, None, 13, None, FoldingRangeKind::Region),
        (17, None, 23, None, FoldingRangeKind::Region),
    ];
    assert_eq!(folds(&mut client, "shapes.pps"), expected);
    client.open_with("extra/lone.pps", "struct Lone {\n}\n");
    assert_eq!(folds(&mut client, "extra/lone.pps"), Vec::default());
}
