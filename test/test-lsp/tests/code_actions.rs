use lsp_types::request::CodeActionRequest;
use lsp_types::{
    CodeAction, CodeActionContext, CodeActionKind, CodeActionOrCommand, CodeActionParams, Range,
    TextDocumentIdentifier,
};
use proto_packet_test_lsp::{LspClient, position_of};
use std::collections::BTreeMap;

/// Gets the code actions at the `needle` in the `file`, as their titles and the text they make.
fn fixes(client: &mut LspClient, file: &str, needle: &str) -> Vec<(String, String)> {
    actions(client, file, needle, None)
}

/// Gets the code actions of the kinds in `only` at the `needle` in the `file`.
///
/// Each action is its title and the text it makes.
fn actions(
    client: &mut LspClient,
    file: &str,
    needle: &str,
    only: Option<Vec<CodeActionKind>>,
) -> Vec<(String, String)> {
    let text: String = client.text(file);
    let start = position_of(text.as_str(), needle, 0);
    let end = position_of(text.as_str(), needle, needle.len() as u32);
    let params: CodeActionParams = CodeActionParams {
        text_document: TextDocumentIdentifier::new(client.uri(file)),
        range: Range::new(start, end),
        context: CodeActionContext {
            only,
            ..CodeActionContext::default()
        },
        work_done_progress_params: Default::default(),
        partial_result_params: Default::default(),
    };
    let actions: Vec<CodeActionOrCommand> = client
        .request::<CodeActionRequest>(params)
        .expect("actions");
    actions
        .into_iter()
        .map(|action: CodeActionOrCommand| {
            let CodeActionOrCommand::CodeAction(CodeAction { title, edit, .. }) = action else {
                panic!("expected a code action");
            };
            let mut edited: BTreeMap<String, String> = client.edited(&edit.expect("an edit"));
            let text: String = edited.remove(file).expect("an edit of the file");
            assert!(edited.is_empty(), "an edit of another file: {edited:?}");
            (title, text)
        })
        .collect()
}

/// Inserts ` = tag_number` into the `member`, before its `;` or its block of options.
fn insert_tag(member: &str, tag_number: &str) -> String {
    let at: usize = member.find([';', '{']).unwrap_or(member.len());
    let before: &str = member[..at].trim_end();
    format!("{before} = {tag_number}{}", &member[before.len()..])
}

#[test]
fn typo() {
    // an unknown type that is a typo of a built-in type
    let mut client: LspClient = LspClient::start();
    let valid: String = client.text("points.pps");
    client.open_with("points.pps", valid.replace("x: u8;", "x: u9;").as_str());
    let found: Vec<(String, String)> = fixes(&mut client, "points.pps", "u9");
    assert_eq!(found, [("Change to `u8`".to_string(), valid)]);
}

#[test]
fn import() {
    // an unknown type that the project declares
    let mut client: LspClient = LspClient::start();
    let text: String = client
        .text("shapes.pps")
        .replace("corner: points.Point = 3;", "lone: Lone = 3;");
    client.open_with("shapes.pps", text.as_str());
    let imported: String = text.replace(
        "import points.Point;\n",
        "import points.Point;\nimport extra.lone.Lone;\n",
    );
    let found: Vec<(String, String)> = fixes(&mut client, "shapes.pps", "Lone");
    assert_eq!(found, [("Import `extra.lone.Lone`".to_string(), imported)]);
}

#[test]
fn no_errors() {
    let mut client: LspClient = LspClient::start();
    client.open("shapes.pps");
    assert_eq!(
        fixes(&mut client, "shapes.pps", "Point = 1"),
        Vec::default()
    );
}

#[test]
fn unused_import() {
    // an unused import is removed, and also by organizing the imports
    let mut client: LspClient = LspClient::start();
    let text: String = client
        .text("shapes.pps")
        .replace("center: Point = 1;", "center: points.Point = 1;");
    client.open_with("shapes.pps", text.as_str());
    assert_eq!(client.diagnostics("shapes.pps").len(), 1);
    let removed: String = text.replace("import points.Point;\n", "");
    let found: Vec<(String, String)> = fixes(&mut client, "shapes.pps", "points.Point;");
    assert_eq!(
        found,
        [
            (
                "Remove the unused import `points.Point`".to_string(),
                removed.clone()
            ),
            ("Organize imports".to_string(), removed),
        ]
    );
}

#[test]
fn only_import() {
    // the only import is removed with the blank line after it
    let mut client: LspClient = LspClient::start();
    let text: String = client
        .text("canvas.pps")
        .replace("Shape returns", "u8 returns");
    client.open_with("canvas.pps", text.as_str());
    assert_eq!(client.diagnostics("canvas.pps").len(), 1);
    let removed: String = text.replace("import shapes.Shape;\n\n", "");
    let found: Vec<(String, String)> = actions(
        &mut client,
        "canvas.pps",
        "shapes.Shape",
        Some(vec![CodeActionKind::QUICKFIX]),
    );
    assert_eq!(
        found,
        [(
            "Remove the unused import `shapes.Shape`".to_string(),
            removed
        )]
    );
}

#[test]
fn organize_imports() {
    // the unused imports are removed and the rest are sorted by name
    let mut client: LspClient = LspClient::start();
    let organized: String = client.text("shapes.pps");
    let text: String = organized.replace(
        "import colors.Color as Shade;\nimport points.Point;\n",
        "import points.Point;\nimport extra.lone.Lone;\nimport colors.Color as Shade;\n",
    );
    client.open_with("shapes.pps", text.as_str());
    assert_eq!(client.diagnostics("shapes.pps").len(), 1);
    let only: Option<Vec<CodeActionKind>> = Some(vec![CodeActionKind::SOURCE]);
    let found: Vec<(String, String)> = actions(&mut client, "shapes.pps", "Shape", only.clone());
    assert_eq!(found, [("Organize imports".to_string(), organized)]);

    // a comment between the imports stays, with no action
    let commented: String = text.replace(
        "import extra.lone.Lone;\n",
        "// The lone type.\nimport extra.lone.Lone;\n",
    );
    client.change("shapes.pps", commented.as_str());
    assert_eq!(client.diagnostics("shapes.pps").len(), 1);
    let found: Vec<(String, String)> = actions(&mut client, "shapes.pps", "Shape", only);
    assert_eq!(found, Vec::default());
}

#[test]
fn tag_number() {
    // a message field or a case without a tag number gets the next one, after the reserved ones
    let mut client: LspClient = LspClient::start();
    let shapes: String = client.text("shapes.pps");
    let colors: String = client.text("colors.pps");
    client.open("shapes.pps");
    client.open("colors.pps");
    let test_cases: &[(&str, &str, &str, &str, &str)] = &[
        (
            "shapes.pps",
            shapes.as_str(),
            "corner: points.Point = 3;",
            "corner: points.Point;",
            "3",
        ),
        (
            "shapes.pps",
            shapes.as_str(),
            "corner: points.Point = 3;",
            "corner: points.Point {\n        config rust.name = \"Corner\";\n    };",
            "3",
        ),
        ("colors.pps", colors.as_str(), "Green = 2;", "Green;", "4"),
    ];
    for (file, valid, member, missing, tag_number) in test_cases {
        let text: String = valid.replace(member, missing);
        client.change(file, text.as_str());
        let line: &str = missing.lines().next().unwrap_or(missing);
        let found: Vec<(String, String)> = actions(
            &mut client,
            file,
            line,
            Some(vec![CodeActionKind::QUICKFIX]),
        );
        let expected: String = text.replacen(missing, insert_tag(missing, tag_number).as_str(), 1);
        assert_eq!(
            found,
            [(format!("Add the tag number `{tag_number}`"), expected)],
            "missing: {missing:?}"
        );
        client.change(file, valid);
    }
}
