use lsp_types::notification::{DidOpenTextDocument, Exit, Initialized, Notification};
use lsp_types::request::{
    CodeActionRequest, Completion, HoverRequest, Initialize, Rename, Request,
    SemanticTokensFullRequest,
};
use lsp_types::{
    ClientCapabilities, CodeAction, CodeActionContext, CodeActionKind, CodeActionOrCommand,
    CodeActionParams, CompletionItem, CompletionItemKind, CompletionParams, CompletionResponse,
    CompletionTextEdit, Diagnostic, DidOpenTextDocumentParams, DocumentChanges, HoverParams,
    InitializeParams, InitializedParams, NumberOrString, Position, Range, RenameParams,
    SemanticTokenType, SemanticTokens, SemanticTokensParams, SemanticTokensResult,
    SemanticTokensServerCapabilities, TextDocumentIdentifier, TextDocumentItem,
    TextDocumentPositionParams, Uri, WorkspaceEdit, WorkspaceFolder,
};
use proto_packet_test_lsp::{LspClient, apply_edits, position_of, range_text};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::str::FromStr;

/// Copies the sample project into a target temp folder with `name`.
fn copy(name: &str) -> PathBuf {
    let root: PathBuf = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(name);
    LspClient::copy_project(root.as_path());
    root
}

/// Gets the code actions at `needle` in `file` as `(title, resulting_text)` pairs.
fn actions(
    client: &mut LspClient,
    file: &str,
    needle: &str,
    only: Option<Vec<CodeActionKind>>,
) -> Vec<(String, String)> {
    let text: String = client.text(file);
    let start: Position = position_of(text.as_str(), needle, 0);
    let end: Position = position_of(text.as_str(), needle, needle.len() as u32);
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
    let found: Vec<CodeActionOrCommand> = client
        .request::<CodeActionRequest>(params)
        .expect("actions");
    found
        .into_iter()
        .map(|action| {
            let CodeActionOrCommand::CodeAction(CodeAction { title, edit, .. }) = action else {
                panic!("expected code action");
            };
            let mut edited: BTreeMap<String, String> = client.edited(&edit.expect("edit"));
            let result: String = edited.remove(file).expect("file edit");
            assert!(edited.is_empty());
            (title, result)
        })
        .collect()
}

/// Gets completion items at `ahead` chars after `needle` in `file`.
fn complete(client: &mut LspClient, file: &str, needle: &str, ahead: u32) -> Vec<CompletionItem> {
    let params: CompletionParams = CompletionParams {
        text_document_position: client.at(file, needle, ahead),
        work_done_progress_params: Default::default(),
        partial_result_params: Default::default(),
        context: None,
    };
    match client.request::<Completion>(params) {
        Some(CompletionResponse::Array(items)) => items,
        other => panic!("expected completion items: {other:?}"),
    }
}

/// Decodes semantic tokens for `file` into `(text, kind)` pairs.
fn decoded_tokens(client: &mut LspClient, file: &str) -> Vec<(String, String)> {
    let Some(SemanticTokensServerCapabilities::SemanticTokensOptions(options)) =
        client.capabilities().semantic_tokens_provider.clone()
    else {
        panic!("expected semantic token capabilities");
    };
    let params: SemanticTokensParams = SemanticTokensParams {
        text_document: TextDocumentIdentifier::new(client.uri(file)),
        work_done_progress_params: Default::default(),
        partial_result_params: Default::default(),
    };
    let Some(SemanticTokensResult::Tokens(SemanticTokens { data, .. })) =
        client.request::<SemanticTokensFullRequest>(params)
    else {
        panic!("expected semantic tokens");
    };
    let text: String = client.text(file);
    let (mut line, mut start): (u32, u32) = (0, 0);
    let mut prev_end: u32 = 0;
    data.iter()
        .map(|token| {
            if token.delta_line > 0 {
                start = 0;
                prev_end = 0;
            }
            line += token.delta_line;
            start += token.delta_start;
            assert!(
                start >= prev_end,
                "overlapping semantic tokens at line {line}: {start} < {prev_end}"
            );
            prev_end = start + token.length;
            let span_text: &str = range_text(
                text.as_str(),
                Range::new(Position::new(line, start), Position::new(line, prev_end)),
            );
            let kind: &SemanticTokenType = &options.legend.token_types[token.token_type as usize];
            (span_text.to_string(), kind.as_str().to_string())
        })
        .collect()
}

#[test]
fn malformed_params_do_not_crash_server() {
    let mut client: LspClient = LspClient::start();
    let response: Value = client.raw_request(HoverRequest::METHOD, json!({ "bad": 123 }));
    let code: Option<i64> = response
        .get("error")
        .and_then(|err| err.get("code"))
        .and_then(Value::as_i64);
    assert_eq!(code, Some(-32602), "response: {response}");

    client.raw_notify(DidOpenTextDocument::METHOD, json!({ "bad": 123 }));

    // The server stays alive and handles normal requests.
    client.open("shapes.pps");
    assert_eq!(client.diagnostics("shapes.pps"), Vec::default());
}

#[test]
fn exit_before_shutdown_exits_nonzero() {
    let mut child: Child = Command::new(LspClient::packet_binary())
        .arg("lsp")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn packet lsp");
    let mut stdin = child.stdin.take().unwrap();
    let mut stdout = BufReader::new(child.stdout.take().unwrap());

    let send = |stdin: &mut std::process::ChildStdin, value: Value| {
        let body: String = value.to_string();
        write!(stdin, "Content-Length: {}\r\n\r\n{body}", body.len()).unwrap();
        stdin.flush().unwrap();
    };

    send(
        &mut stdin,
        json!({
            "jsonrpc": "2.0",
            "id": 1,
            "method": Initialize::METHOD,
            "params": InitializeParams::default()
        }),
    );

    // Read the initialize response.
    let mut content_len: usize = 0;
    loop {
        let mut line: String = String::default();
        stdout.read_line(&mut line).unwrap();
        let trimmed: &str = line.trim();
        if trimmed.is_empty() {
            break;
        }
        if let Some((name, val)) = trimmed.split_once(':')
            && name.eq_ignore_ascii_case("content-length")
        {
            content_len = val.trim().parse().unwrap();
        }
    }
    let mut body: Vec<u8> = vec![0; content_len];
    stdout.read_exact(&mut body).unwrap();

    send(
        &mut stdin,
        json!({
            "jsonrpc": "2.0",
            "method": Initialized::METHOD,
            "params": InitializedParams {}
        }),
    );
    send(
        &mut stdin,
        json!({
            "jsonrpc": "2.0",
            "method": Exit::METHOD,
            "params": Value::Null
        }),
    );

    let status = child.wait().expect("wait for server");
    assert!(!status.success(), "expected non-zero exit status: {status}");
}

#[test]
fn quick_fix_tag_overflow_and_reversed_reserved() {
    let mut client: LspClient = LspClient::start();
    let overflow_text: &str = "message M {\n    a: u8 = 4294967295;\n    b: u8;\n}\n";
    client.open_with("points.pps", overflow_text);
    let found = actions(
        &mut client,
        "points.pps",
        "b: u8;",
        Some(vec![CodeActionKind::QUICKFIX]),
    );
    assert!(
        found.is_empty(),
        "expected no tag fix on overflow: {found:?}"
    );

    let reversed_text: &str = "message M {\n    reserved 10 to 5;\n    a: u8;\n}\n";
    client.change("points.pps", reversed_text);
    let found = actions(
        &mut client,
        "points.pps",
        "a: u8;",
        Some(vec![CodeActionKind::QUICKFIX]),
    );
    assert_eq!(
        found,
        [(
            "Add the tag number `11`".to_string(),
            "message M {\n    reserved 10 to 5;\n    a: u8 = 11;\n}\n".to_string()
        )]
    );
}

#[test]
fn import_edits_shared_line_multiline_and_no_trailing_newline() {
    let mut client: LspClient = LspClient::start();

    // Shared line with a declaration must not delete the declaration or organize imports.
    let shared: &str = "import points.Point; struct Lone {\n    x: u8;\n}\n";
    client.open_with("extra/lone.pps", shared);
    assert_eq!(client.diagnostics("extra/lone.pps").len(), 1);
    let found = actions(&mut client, "extra/lone.pps", "points.Point", None);
    assert_eq!(
        found,
        [(
            "Remove the unused import `points.Point`".to_string(),
            "struct Lone {\n    x: u8;\n}\n".to_string()
        )]
    );

    // Multi-line import removes cleanly via quick fix and is skipped by organize imports.
    let multiline: &str = "import\n    points.Point;\n\nstruct Lone {\n    x: u8;\n}\n";
    client.change("extra/lone.pps", multiline);
    assert_eq!(client.diagnostics("extra/lone.pps").len(), 1);
    let found = actions(&mut client, "extra/lone.pps", "points.Point", None);
    assert_eq!(
        found,
        [(
            "Remove the unused import `points.Point`".to_string(),
            "struct Lone {\n    x: u8;\n}\n".to_string()
        )]
    );

    // Unused imports without a trailing newline organize cleanly to an empty file.
    let no_eof_nl: &str = "import points.Point;\nimport colors.Color as Shade;";
    client.change("extra/lone.pps", no_eof_nl);
    let found = actions(
        &mut client,
        "extra/lone.pps",
        "Point",
        Some(vec![CodeActionKind::SOURCE_ORGANIZE_IMPORTS]),
    );
    assert_eq!(found, [("Organize imports".to_string(), String::default())]);

    // Unsorted imports without a trailing newline sort cleanly without adding a trailing newline.
    client.open_with("canvas.pps", "struct Broken {");
    client.change("extra/lone.pps", no_eof_nl);
    let found = actions(
        &mut client,
        "extra/lone.pps",
        "Point",
        Some(vec![CodeActionKind::SOURCE_ORGANIZE_IMPORTS]),
    );
    assert_eq!(
        found,
        [(
            "Organize imports".to_string(),
            "import colors.Color as Shade;\nimport points.Point;".to_string()
        )]
    );
    client.close("canvas.pps");

    // Adding an import when an import shares a line with a declaration preserves the declaration.
    let shared_add: &str = "import points.Point; struct Lone {\n    p: Point;\n    c: Color;\n}\n";
    client.change("extra/lone.pps", shared_add);
    let found = actions(
        &mut client,
        "extra/lone.pps",
        "Color",
        Some(vec![CodeActionKind::QUICKFIX]),
    );
    assert_eq!(
        found,
        [(
            "Import `colors.Color`".to_string(),
            "import points.Point;\nimport colors.Color; struct Lone {\n    p: Point;\n    c: Color;\n}\n"
                .to_string()
        )]
    );
}

#[test]
fn crlf_positions_and_completions() {
    let mut client: LspClient = LspClient::start();
    let crlf: String = client
        .text("shapes.pps")
        .replace('\n', "\r\n")
        .replace("    corner: points.Point = 3;", "    size: ");
    client.open_with("shapes.pps", crlf.as_str());

    let items: Vec<CompletionItem> = complete(&mut client, "shapes.pps", "size: ", 6);
    let item: &CompletionItem = items
        .iter()
        .find(|item| item.label == "u8")
        .expect("u8 completion");
    let Some(CompletionTextEdit::Edit(edit)) = &item.text_edit else {
        panic!("expected edit");
    };
    let applied: String = apply_edits(crlf.as_str(), std::slice::from_ref(edit));
    assert_eq!(applied, crlf.replace("    size: \r\n", "    size: u8\r\n"));
}

#[test]
fn semantic_tokens_config_keyword_and_multiline() {
    let mut client: LspClient = LspClient::start();
    let text: &str = "struct S {\n    config foo.map = true;\n    config bar\n        .baz = false;\n    x: u8;\n}\n";
    client.open_with("points.pps", text);
    let found: Vec<(String, String)> = decoded_tokens(&mut client, "points.pps");
    assert!(found.contains(&("foo.map".to_string(), "decorator".to_string())));
    assert!(!found.contains(&("map".to_string(), "keyword".to_string())));
    assert!(found.contains(&("bar".to_string(), "decorator".to_string())));
    assert!(found.contains(&("baz".to_string(), "decorator".to_string())));
}

#[test]
fn direct_rename_on_alias_returns_none() {
    let mut client: LspClient = LspClient::start();
    client.open("shapes.pps");
    for needle in ["Shade = 2", "Shade;"] {
        let params: RenameParams = RenameParams {
            text_document_position: client.at("shapes.pps", needle, 1),
            new_name: "Hue".to_string(),
            work_done_progress_params: Default::default(),
        };
        let result: Option<WorkspaceEdit> = client.request::<Rename>(params);
        assert_eq!(result, None, "needle: {needle}");
    }
}

#[test]
fn completion_contexts_and_already_imported_qualified() {
    let mut client: LspClient = LspClient::start();
    let text: &str = "\
import points.Point;

message Shape {
    // x: 
    config rust.name = \"x: \";
    reserved 1, ;
    a: fixed<;
    b: fixed<10, ;
    c: points. = 1;
}
";
    client.open_with("shapes.pps", text);
    for (needle, ahead) in [
        ("// x: ", 6),
        ("\"x: ", 4),
        ("reserved 1, ", 12),
        ("fixed<", 6),
        ("fixed<10, ", 10),
    ] {
        let items: Vec<CompletionItem> = complete(&mut client, "shapes.pps", needle, ahead);
        assert!(
            items.is_empty(),
            "expected no items at `{needle}`: {items:?}"
        );
    }

    let items: Vec<CompletionItem> = complete(&mut client, "shapes.pps", "c: points.", 10);
    let has_qualified: bool = items.iter().any(|item| item.label == "points.Point");
    assert!(has_qualified, "expected points.Point in {items:?}");
}

#[test]
fn open_leaf_file_receives_project_errors() {
    let root: PathBuf = copy("leaf_project_error");
    std::fs::create_dir_all(root.join("points")).unwrap();
    std::fs::write(
        root.join("points/sub.pps"),
        "struct Other {\n    v: u8;\n}\n",
    )
    .unwrap();

    let mut client: LspClient = LspClient::start_with(root, ClientCapabilities::default());
    let conflicted_points: String = format!(
        "{}\nstruct Sub {{\n    v: u8;\n}}\n",
        client.text("points.pps")
    );
    client.open_with("points.pps", conflicted_points.as_str());
    client.open("shapes.pps");

    let diagnostics: Vec<Diagnostic> = client.diagnostics("points.pps");
    let codes: Vec<String> = diagnostics
        .iter()
        .filter_map(|d| match &d.code {
            Some(NumberOrString::String(code)) => Some(code.clone()),
            _ => None,
        })
        .collect();
    assert_eq!(codes, ["G_MOD_NAME_CONFLICT"]);
}

#[test]
fn untitled_buffer_supports_features() {
    let mut client: LspClient = LspClient::start();
    let uri: Uri = Uri::from_str("untitled:Untitled-1").unwrap();
    let text: &str = "struct Boxed {\n    x: u9;\n    y: box Boxed;\n    z: \n}\n";
    client.notify::<DidOpenTextDocument>(DidOpenTextDocumentParams {
        text_document: TextDocumentItem::new(uri.clone(), "pps".to_string(), 1, text.to_string()),
    });

    let hover = client.request::<HoverRequest>(HoverParams {
        text_document_position_params: TextDocumentPositionParams::new(
            TextDocumentIdentifier::new(uri.clone()),
            position_of(text, "box Boxed", 5),
        ),
        work_done_progress_params: Default::default(),
    });
    assert!(hover.is_some(), "expected hover in untitled buffer");

    let completion = client.request::<Completion>(CompletionParams {
        text_document_position: TextDocumentPositionParams::new(
            TextDocumentIdentifier::new(uri.clone()),
            position_of(text, "z: ", 3),
        ),
        work_done_progress_params: Default::default(),
        partial_result_params: Default::default(),
        context: None,
    });
    let Some(CompletionResponse::Array(items)) = completion else {
        panic!("expected completion items in untitled buffer");
    };
    assert!(items.iter().any(|item| item.label == "Boxed"));
    assert!(items.iter().any(|item| item.label == "u8"));

    let tokens = client.request::<SemanticTokensFullRequest>(SemanticTokensParams {
        text_document: TextDocumentIdentifier::new(uri.clone()),
        work_done_progress_params: Default::default(),
        partial_result_params: Default::default(),
    });
    assert!(
        tokens.is_some(),
        "expected semantic tokens in untitled buffer"
    );

    let actions = client
        .request::<CodeActionRequest>(CodeActionParams {
            text_document: TextDocumentIdentifier::new(uri.clone()),
            range: Range::new(position_of(text, "u9", 0), position_of(text, "u9", 2)),
            context: CodeActionContext::default(),
            work_done_progress_params: Default::default(),
            partial_result_params: Default::default(),
        })
        .expect("actions in untitled buffer");
    let has_u8_fix: bool = actions.iter().any(|action| {
        matches!(
            action,
            CodeActionOrCommand::CodeAction(CodeAction {
                title,
                edit: Some(WorkspaceEdit {
                    document_changes: Some(DocumentChanges::Edits(edits)),
                    ..
                }),
                ..
            }) if title == "Change to `u8`" && edits.len() == 1 && edits[0].text_document.uri == uri
        )
    });
    assert!(
        has_u8_fix,
        "expected quick fix for u9 in untitled buffer: {actions:?}"
    );
}

#[cfg(unix)]
#[test]
fn symlinked_folder_and_workspace_root() {
    let root: PathBuf = copy("symlink_workspace");
    std::os::unix::fs::symlink(root.join("extra"), root.join("linked_dir")).unwrap();
    let folder_uri: Uri = Uri::from_str(&format!("file://{}", root.display())).unwrap();
    let folders: Vec<WorkspaceFolder> = vec![WorkspaceFolder {
        uri: folder_uri,
        name: "project".to_string(),
    }];

    let mut client: LspClient =
        LspClient::start_with_folders(root, ClientCapabilities::default(), Some(folders));
    let text: String = format!(
        "{}\nstruct User {{\n    p: \n}}\n",
        client.text("extra/lone.pps")
    );
    client.open_with("extra/lone.pps", text.as_str());

    let items: Vec<CompletionItem> = complete(&mut client, "extra/lone.pps", "p: ", 3);
    let type_labels: Vec<&str> = items
        .iter()
        .filter(|item| {
            matches!(
                item.kind,
                Some(
                    CompletionItemKind::STRUCT
                        | CompletionItemKind::CLASS
                        | CompletionItemKind::ENUM
                        | CompletionItemKind::INTERFACE
                )
            )
        })
        .map(|item| item.label.as_str())
        .collect();
    assert!(
        type_labels.contains(&"Point") && type_labels.contains(&"Shape"),
        "expected project types despite symlinked folder: {type_labels:?}"
    );
}

#[test]
fn post_surrogate_utf16_positions_and_crlf() {
    let mut client: LspClient = LspClient::start();
    // Each emoji is 4 UTF-8 bytes and 2 UTF-16 code units.
    let text: &str = "import points.Point;\r\n\r\nstruct Emoji {\r\n    config note = \"😀😀\"; p: Point;\r\n    q: \r\n}\r\n";
    client.open_with("extra/emoji.pps", text);

    // Hover on `Point` after two surrogate-pair emojis on the same CRLF line.
    let hover = client.request::<HoverRequest>(HoverParams {
        text_document_position_params: client.at("extra/emoji.pps", "p: Point", 4),
        work_done_progress_params: Default::default(),
    });
    assert!(hover.is_some(), "expected hover on Point after emoji");

    // Semantic tokens decode cleanly without overlapping or splitting UTF-16 surrogates.
    let tokens: Vec<(String, String)> = decoded_tokens(&mut client, "extra/emoji.pps");
    assert!(
        tokens.contains(&("Point".to_string(), "struct".to_string())),
        "expected Point struct token: {tokens:?}"
    );

    // Completion on the line following the emoji + CRLF line inserts cleanly before `\r\n`.
    let items: Vec<CompletionItem> = complete(&mut client, "extra/emoji.pps", "q: ", 3);
    let item: &CompletionItem = items
        .iter()
        .find(|item| item.label == "Point")
        .expect("Point completion");
    let Some(CompletionTextEdit::Edit(edit)) = &item.text_edit else {
        panic!("expected edit");
    };
    let applied: String = apply_edits(text, std::slice::from_ref(edit));
    assert_eq!(applied, text.replace("    q: \r\n", "    q: Point\r\n"));
}
