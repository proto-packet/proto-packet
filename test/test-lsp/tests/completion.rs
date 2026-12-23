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
    // the types of the file and its imports, the built-in types, and the other types of the project
    let mut client: LspClient = LspClient::start();
    let text: String = client
        .text("shapes.pps")
        .replace("    corner: points.Point = 3;", "    size: ");
    client.open_with("shapes.pps", text.as_str());
    let items: Vec<CompletionItem> = complete(&mut client, "shapes.pps", "size: ", 6);

    // an import with an alias is its alias, and the types that need an import are last
    assert_eq!(
        labels(&items, &TYPE_KINDS),
        ["Outline", "Point", "Shade", "Shape", "Canvas", "Lone"]
    );
    let keywords: Vec<&str> = labels(&items, &[CompletionItemKind::KEYWORD]);
    assert_eq!(keywords.len() + TYPE_KINDS.len() + 2, items.len());
    for expected in [
        "u8", "string", "f64", "f16", "p8", "bigint", "date", "set", "map", "option", "fixed",
        "box",
    ] {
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
fn sub_service() {
    // a service of another file adds its import
    let mut client: LspClient = LspClient::start();
    let text: &str = "service Gallery {\n    canvas: \n}\n";
    client.open_with("colors.pps", text);
    let items: Vec<CompletionItem> = complete(&mut client, "colors.pps", "canvas: ", 8);
    let completed: String = completed(text, &items, "Canvas");
    assert_eq!(
        completed,
        "import canvas.Canvas;\n\nservice Gallery {\n    canvas: Canvas\n}\n"
    );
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
    // a name that isn't a type or a keyword has no completions
    let mut client: LspClient = LspClient::start();
    client.open("shapes.pps");
    for (needle, ahead) in [("Shape {", 2), ("Outline {", 2), ("= 1;", 3)] {
        let items: Vec<CompletionItem> = complete(&mut client, "shapes.pps", needle, ahead);
        assert_eq!(items, Vec::default(), "needle: {needle:?}");
    }
}

#[test]
fn keywords_of_a_file() {
    // a statement of a file is an import before the first type, and a type
    let mut client: LspClient = LspClient::start();
    client.open_with("extra/lone.pps", "im");
    let items: Vec<CompletionItem> = complete(&mut client, "extra/lone.pps", "im", 2);
    let expected: [&str; 7] = [
        "import",
        "struct",
        "message",
        "enum",
        "variant",
        "service",
        "deprecated",
    ];
    assert_eq!(labels(&items, &[CompletionItemKind::KEYWORD]), expected);
    assert_eq!(completed("im", &items, "import"), "import");
    let text: String = format!("{}\nst", client.text("shapes.pps"));
    client.open_with("shapes.pps", text.as_str());
    let items: Vec<CompletionItem> = complete(&mut client, "shapes.pps", "\nst", 3);
    assert_eq!(
        labels(&items, &[CompletionItemKind::KEYWORD]),
        expected[1..]
    );

    // a type follows `deprecated`
    let text: String = text.replace("\nst", "\ndeprecated ");
    client.change("shapes.pps", text.as_str());
    let items: Vec<CompletionItem> = complete(&mut client, "shapes.pps", "deprecated ", 11);
    assert_eq!(
        labels(&items, &[CompletionItemKind::KEYWORD]),
        expected[1..6]
    );
}

#[test]
fn keywords_of_a_body() {
    // a statement of a body is a config, a reserved statement or a deprecated member
    let mut client: LspClient = LspClient::start();
    let original: String = client.text("shapes.pps");
    let text: String = original.replace("message Shape {\n", "message Shape {\n    r\n");
    client.open_with("shapes.pps", text.as_str());
    let items: Vec<CompletionItem> = complete(&mut client, "shapes.pps", "    r\n", 5);
    let keywords: Vec<&str> = labels(&items, &[CompletionItemKind::KEYWORD]);
    assert_eq!(keywords, ["config", "reserved", "deprecated"]);
    assert_eq!(
        completed(text.as_str(), &items, "reserved"),
        text.replace("    r\n", "    reserved\n")
    );

    // only a member follows a member, and a struct reserves nothing
    let text: String = original.replace(
        "    corner: points.Point = 3;",
        "    corner: points.Point = 3;\n    d",
    );
    client.change("shapes.pps", text.as_str());
    let items: Vec<CompletionItem> = complete(&mut client, "shapes.pps", "    d", 5);
    assert_eq!(
        labels(&items, &[CompletionItemKind::KEYWORD]),
        ["deprecated"]
    );
    let text: &str = "struct Point {\n    \n    x: u8;\n}\n";
    client.open_with("points.pps", text);
    let items: Vec<CompletionItem> = complete(&mut client, "points.pps", "    \n", 4);
    let keywords: Vec<&str> = labels(&items, &[CompletionItemKind::KEYWORD]);
    assert_eq!(keywords, ["config", "deprecated"]);

    // the config block of a member has config statements
    let text: &str = "struct Point {\n    x: u8 {\n        c\n    }\n}\n";
    client.change("points.pps", text);
    let items: Vec<CompletionItem> = complete(&mut client, "points.pps", "        c", 9);
    assert_eq!(labels(&items, &[CompletionItemKind::KEYWORD]), ["config"]);
}

#[test]
fn config_names() {
    // the config names that the generators read, in the order of their languages
    let mut client: LspClient = LspClient::start();
    let text: &str = "struct Point {\n    config rust.n\n    x: u8;\n}\n";
    client.open_with("points.pps", text);
    let items: Vec<CompletionItem> = complete(&mut client, "points.pps", "rust.n", 6);
    let names: Vec<&str> = labels(&items, &[CompletionItemKind::PROPERTY]);
    assert_eq!(names.len(), items.len());
    assert_eq!(
        names,
        [
            "c.name",
            "cpp.name",
            "csharp.name",
            "go.name",
            "java.name",
            "javascript.name",
            "kotlin.name",
            "python.name",
            "rust.name",
            "typescript.name",
        ]
    );
    let rust: &CompletionItem = &items[8];
    assert_eq!(rust.detail.as_deref(), Some("Rust"));
    let expected: String = text.replace("rust.n\n", "rust.name\n");
    assert_eq!(completed(text, &items, "rust.name"), expected);
}
