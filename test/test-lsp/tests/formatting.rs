use lsp_types::request::Formatting;
use lsp_types::{DocumentFormattingParams, FormattingOptions, TextDocumentIdentifier, TextEdit};
use proto_packet_test_lsp::{LspClient, apply_edits};

/// Gets the params that format the `file`.
fn params(client: &LspClient, file: &str) -> DocumentFormattingParams {
    DocumentFormattingParams {
        text_document: TextDocumentIdentifier::new(client.uri(file)),
        options: FormattingOptions::default(),
        work_done_progress_params: Default::default(),
    }
}

#[test]
fn unformatted() {
    let mut client: LspClient = LspClient::start();
    let formatted: String = client.text("points.pps");
    let text: String = formatted
        .replace("    x: u8;", "x :u8 ;")
        .replace("struct Point {", "struct   Point{");
    client.open_with("points.pps", text.as_str());
    let edits: Vec<TextEdit> = client
        .request::<Formatting>(params(&client, "points.pps"))
        .expect("edits");
    assert_eq!(apply_edits(text.as_str(), &edits), formatted);
}

#[test]
fn formatted() {
    // a formatted file has no edits
    let mut client: LspClient = LspClient::start();
    client.open("points.pps");
    let edits: Option<Vec<TextEdit>> = client.request::<Formatting>(params(&client, "points.pps"));
    assert_eq!(edits, Some(Vec::default()));
}

#[test]
fn not_parsed() {
    // a file that can't be parsed isn't formatted
    let mut client: LspClient = LspClient::start();
    client.open_with("points.pps", "struct Point {");
    let edits: Option<Vec<TextEdit>> = client.request::<Formatting>(params(&client, "points.pps"));
    assert_eq!(edits, None);
}

#[test]
fn wide_chars() {
    // the edit replaces the whole text, whose end counts UTF-16 code units
    let mut client: LspClient = LspClient::start();
    let text: &str = "// A pöint 𝄞.\nstruct   Point{}  // é𝄞";
    client.open_with("points.pps", text);
    let edits: Vec<TextEdit> = client
        .request::<Formatting>(params(&client, "points.pps"))
        .expect("edits");
    let formatted: String = apply_edits(text, &edits);
    assert_eq!(formatted, "// A pöint 𝄞.\nstruct Point {} // é𝄞\n");
}
