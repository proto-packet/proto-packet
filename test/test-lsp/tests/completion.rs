use lsp_types::request::Completion;
use lsp_types::{CompletionItem, CompletionParams, CompletionResponse, TextEdit};
use proto_packet_test_lsp::{LspClient, apply_edits};

/// Gets the completions at the `ahead` chars after the start of the `needle` in the `file`.
fn complete(client: &mut LspClient, file: &str, needle: &str, ahead: u32) -> Vec<CompletionItem> {
    let params: CompletionParams = CompletionParams {
        text_document_position: client.at(file, needle, ahead),
        work_done_progress_params: Default::default(),
        partial_result_params: Default::default(),
        context: None,
    };
    match client.request::<Completion>(params) {
        Some(CompletionResponse::Array(items)) => items,
        response => panic!("expected items: {response:?}"),
    }
}

/// Gets the labels of the `items`, in order.
fn labels(items: &[CompletionItem]) -> Vec<&str> {
    let mut labels: Vec<&str> = items
        .iter()
        .map(|item: &CompletionItem| item.label.as_str())
        .collect();
    labels.sort_unstable();
    labels
}

#[test]
fn types() {
    // the types of the file & its imports, the built-in types, & the other types of the project
    let mut client: LspClient = LspClient::start();
    let text: String = client
        .text("shapes.pps")
        .replace("    corner: points.Point = 3;", "    size: ");
    client.open_with("shapes.pps", text.as_str());
    let items: Vec<CompletionItem> = complete(&mut client, "shapes.pps", "size: ", 6);
    let labels: Vec<&str> = labels(&items);
    for expected in [
        "Outline", "Shape", "Point", "Shade", "u8", "string", "set", "map", "option", "box", "Lone",
    ] {
        assert!(
            labels.contains(&expected),
            "expected {expected}: {labels:?}"
        );
    }
    assert!(
        !labels.contains(&"Color"),
        "an import with an alias: {labels:?}"
    );
}

#[test]
fn imported_type() {
    // a type of another file adds its import
    let mut client: LspClient = LspClient::start();
    let text: String = client
        .text("shapes.pps")
        .replace("    corner: points.Point = 3;", "    lone: Lo");
    client.open_with("shapes.pps", text.as_str());
    let items: Vec<CompletionItem> = complete(&mut client, "shapes.pps", "lone: Lo", 8);
    let lone: &CompletionItem = items
        .iter()
        .find(|item: &&CompletionItem| item.label == "Lone")
        .expect("the completion of Lone");
    let edits: Vec<TextEdit> = lone.additional_text_edits.clone().expect("an import edit");
    let imported: String = apply_edits(text.as_str(), &edits);
    assert!(
        imported.contains("import points.Point;\nimport extra.lone.Lone;\n"),
        "{imported}"
    );
}

#[test]
fn imports() {
    // the qualified names that aren't imported yet
    let mut client: LspClient = LspClient::start();
    let text: String = client
        .text("shapes.pps")
        .replace("import points.Point;\n", "import points.Point;\nimport \n");
    client.open_with("shapes.pps", text.as_str());
    let items: Vec<CompletionItem> = complete(&mut client, "shapes.pps", "import \n", 7);
    assert_eq!(labels(&items), ["canvas.Canvas", "extra.lone.Lone"]);
}

#[test]
fn other_places() {
    // a name that isn't a type has no completions
    let mut client: LspClient = LspClient::start();
    client.open("shapes.pps");
    for needle in ["center:", "Shape {", "Thin:"] {
        let items: Vec<CompletionItem> = complete(&mut client, "shapes.pps", needle, 2);
        assert_eq!(items, Vec::default(), "needle: {needle:?}");
    }
}
