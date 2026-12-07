use lsp_types::request::Completion;
use lsp_types::{
    CompletionItem, CompletionItemKind, CompletionParams, CompletionResponse, CompletionTextEdit,
    TextEdit,
};
use proto_packet_test_lsp::{LspClient, apply_edits};

/// Gets the completions at the `ahead` chars after the start of the `needle` in the `file`.
///
/// They are in the order an editor lists them, which is by their sort texts.
fn complete(client: &mut LspClient, file: &str, needle: &str, ahead: u32) -> Vec<CompletionItem> {
    let params: CompletionParams = CompletionParams {
        text_document_position: client.at(file, needle, ahead),
        work_done_progress_params: Default::default(),
        partial_result_params: Default::default(),
        context: None,
    };
    let mut items: Vec<CompletionItem> = match client.request::<Completion>(params) {
        Some(CompletionResponse::Array(items)) => items,
        response => panic!("expected items: {response:?}"),
    };
    items.sort_by(|a: &CompletionItem, b: &CompletionItem| a.sort_text.cmp(&b.sort_text));
    items
}

/// Gets the labels of the `items` of the `kinds`, in order.
fn labels<'a>(items: &'a [CompletionItem], kinds: &[CompletionItemKind]) -> Vec<&'a str> {
    items
        .iter()
        .filter(|item: &&CompletionItem| kinds.contains(&item.kind.expect("a kind")))
        .map(|item: &CompletionItem| item.label.as_str())
        .collect()
}

/// Gets the `text` with the edits of the item of the `items` with the `label`.
fn completed(text: &str, items: &[CompletionItem], label: &str) -> String {
    let item: &CompletionItem = items
        .iter()
        .find(|item: &&CompletionItem| item.label == label)
        .unwrap_or_else(|| panic!("no completion of {label}"));
    let Some(CompletionTextEdit::Edit(edit)) = &item.text_edit else {
        panic!("expected a text edit: {item:?}");
    };
    let mut edits: Vec<TextEdit> = item.additional_text_edits.clone().unwrap_or_default();
    edits.push(edit.clone());
    apply_edits(text, &edits)
}

/// The kinds of the completions that are types of the project.
const TYPE_KINDS: [CompletionItemKind; 4] = [
    CompletionItemKind::STRUCT,
    CompletionItemKind::CLASS,
    CompletionItemKind::ENUM,
    CompletionItemKind::INTERFACE,
];

#[test]
fn types() {
    // the types of the file & its imports, the built-in types, & the other types of the project
    let mut client: LspClient = LspClient::start();
    let text: String = client
        .text("shapes.pps")
        .replace("    corner: points.Point = 3;", "    size: ");
    client.open_with("shapes.pps", text.as_str());
    let items: Vec<CompletionItem> = complete(&mut client, "shapes.pps", "size: ", 6);

    // an import with an alias is its alias, & the types that need an import are last
    assert_eq!(
        labels(&items, &TYPE_KINDS),
        ["Outline", "Point", "Shade", "Shape", "Canvas", "Lone"]
    );
    let keywords: Vec<&str> = labels(&items, &[CompletionItemKind::KEYWORD]);
    assert_eq!(keywords.len() + TYPE_KINDS.len() + 2, items.len());
    for expected in ["u8", "string", "f64", "date", "set", "map", "option", "box"] {
        assert!(
            keywords.contains(&expected),
            "expected {expected}: {keywords:?}"
        );
    }

    // a completion replaces the name that is being written, which is empty here
    let completed: String = completed(text.as_str(), &items, "u8");
    assert_eq!(completed, text.replace("    size: ", "    size: u8"));
}

#[test]
fn type_in_a_type() {
    // a type inside another type can't be boxed
    let mut client: LspClient = LspClient::start();
    let text: String = client
        .text("shapes.pps")
        .replace("    corner: points.Point = 3;", "    size: option<P");
    client.open_with("shapes.pps", text.as_str());
    let items: Vec<CompletionItem> = complete(&mut client, "shapes.pps", "option<P", 8);
    let keywords: Vec<&str> = labels(&items, &[CompletionItemKind::KEYWORD]);
    assert!(keywords.contains(&"option"), "{keywords:?}");
    assert!(!keywords.contains(&"box"), "{keywords:?}");
    let completed: String = completed(text.as_str(), &items, "Point");
    assert_eq!(completed, text.replace("option<P", "option<Point"));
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
    let expected: String = text.replace("    lone: Lo", "    lone: Lone").replace(
        "import points.Point;\n",
        "import points.Point;\nimport extra.lone.Lone;\n",
    );
    assert_eq!(completed(text.as_str(), &items, "Lone"), expected);
}

#[test]
fn qualified_type() {
    // a qualified name completes the qualified names, which the `.` asks for
    let mut client: LspClient = LspClient::start();
    let text: String = client
        .text("shapes.pps")
        .replace("    corner: points.Point = 3;", "    lone: extra.");
    client.open_with("shapes.pps", text.as_str());
    let items: Vec<CompletionItem> = complete(&mut client, "shapes.pps", "lone: extra.", 12);
    assert_eq!(
        labels(&items, &TYPE_KINDS),
        [
            "Outline",
            "Point",
            "Shade",
            "Shape",
            "canvas.Canvas",
            "extra.lone.Lone"
        ]
    );
    let expected: String = text.replace("    lone: extra.", "    lone: extra.lone.Lone");
    assert_eq!(
        completed(text.as_str(), &items, "extra.lone.Lone"),
        expected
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
    assert_eq!(
        labels(&items, &TYPE_KINDS),
        ["canvas.Canvas", "extra.lone.Lone"]
    );
    assert_eq!(items.len(), 2);
    let expected: String = text.replace("import \n", "import extra.lone.Lone\n");
    assert_eq!(
        completed(text.as_str(), &items, "extra.lone.Lone"),
        expected
    );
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
