use lsp_types::notification::DidChangeWatchedFiles;
use lsp_types::request::{
    CodeActionRequest, Completion, GotoDefinition, HoverRequest, PrepareRenameRequest, References,
    Rename,
};
use lsp_types::{
    ClientCapabilities, CodeActionContext, CodeActionOrCommand, CodeActionParams, CompletionParams,
    CompletionResponse, Diagnostic, DidChangeWatchedFilesParams, FileChangeType, FileEvent,
    GotoDefinitionParams, GotoDefinitionResponse, HoverContents, HoverParams, Location,
    ReferenceContext, ReferenceParams, RenameParams, TextDocumentIdentifier,
};
use proto_packet_test_lsp::{LspClient, range_text};
use std::path::{Path, PathBuf};
use std::process::Command;

/// The schema file of the project with dependencies.
const TABLE: &str = "game/schema/table.pps";

/// Starts a client of the projects of the linked crates, with the schema file open.
fn start() -> LspClient {
    let tests: &Path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("the tests");
    let root: PathBuf = tests.join("test-dependencies");
    let mut client: LspClient = LspClient::start_with(root, ClientCapabilities::default());
    client.open(TABLE);
    client
}

/// Gets the file of the `location` and the text it is at.
fn found(client: &LspClient, location: &Location) -> (String, String) {
    let file: String = client.file_of(&location.uri);
    let text: String = client.text(file.as_str());
    let name: &str = range_text(text.as_str(), location.range);
    (file, name.to_string())
}

#[test]
fn diagnostics() {
    let mut client: LspClient = start();
    assert_eq!(client.diagnostics(TABLE), Vec::default());

    // a type the dependency doesn't have
    let text: String = client
        .text(TABLE)
        .replace("core.money.Bill;", "core.money.Bil;");
    client.change(TABLE, text.as_str());
    let diagnostics: Vec<Diagnostic> = client.diagnostics(TABLE);
    assert_eq!(diagnostics.len(), 1, "{diagnostics:?}");
    assert!(diagnostics[0].message.contains("core.money.Bil"));
}

#[test]
fn definition() {
    let mut client: LspClient = start();
    let test_cases: &[(&str, &str, &str)] = &[
        ("Amount>;", "core/schema/money.pps", "Amount"),
        ("Point;\n\n    // Plain", "core/schema/shapes.pps", "Point"),
        ("Deck = 2", "cards/schema/deck.pps", "Deck"),
    ];
    for (needle, file, name) in test_cases {
        let params: GotoDefinitionParams = GotoDefinitionParams {
            text_document_position_params: client.at(TABLE, needle, 1),
            work_done_progress_params: Default::default(),
            partial_result_params: Default::default(),
        };
        let Some(GotoDefinitionResponse::Scalar(location)) =
            client.request::<GotoDefinition>(params)
        else {
            panic!("expected one location: {needle:?}");
        };
        let expected: (String, String) = (file.to_string(), name.to_string());
        assert_eq!(found(&client, &location), expected, "needle: {needle:?}");
    }
}

#[test]
fn hover() {
    let mut client: LspClient = start();
    let params: HoverParams = HoverParams {
        text_document_position_params: client.at(TABLE, "Amount>;", 1),
        work_done_progress_params: Default::default(),
    };
    let hover = client.request::<HoverRequest>(params).expect("a hover");
    let HoverContents::Markup(markup) = hover.contents else {
        panic!("expected markup");
    };
    assert!(markup.value.contains("// An amount of money."));

    // the layout table of a struct of a dependency
    assert!(markup.value.contains("| `units` |"), "{}", markup.value);
}

#[test]
fn completion() {
    let mut client: LspClient = start();
    let text: String = client.text(TABLE).replace("import cards.deck.Card;\n", "");
    client.change(TABLE, text.as_str());
    let params: CompletionParams = CompletionParams {
        text_document_position: client.at(TABLE, "Card = 1", 2),
        work_done_progress_params: Default::default(),
        partial_result_params: Default::default(),
        context: None,
    };
    let Some(CompletionResponse::Array(items)) = client.request::<Completion>(params) else {
        panic!("expected items");
    };
    let card = items
        .iter()
        .find(|item| item.label == "Card")
        .expect("the card");
    let edits = card.additional_text_edits.as_ref().expect("an import");
    assert!(edits[0].new_text.contains("import cards.deck.Card;"));
}

#[test]
fn import_fix() {
    let mut client: LspClient = start();
    let text: String = client.text(TABLE).replace("import cards.deck.Card;\n", "");
    client.change(TABLE, text.as_str());
    let start = client.at(TABLE, "Card = 1", 0).position;
    let params: CodeActionParams = CodeActionParams {
        text_document: TextDocumentIdentifier::new(client.uri(TABLE)),
        range: lsp_types::Range::new(start, start),
        context: CodeActionContext::default(),
        work_done_progress_params: Default::default(),
        partial_result_params: Default::default(),
    };
    let actions: Vec<CodeActionOrCommand> = client
        .request::<CodeActionRequest>(params)
        .expect("actions");
    let is_import = |action: &CodeActionOrCommand| {
        matches!(action, CodeActionOrCommand::CodeAction(action)
            if action.title.contains("cards.deck.Card"))
    };
    assert!(actions.iter().any(is_import), "{actions:?}");
}

#[test]
fn references() {
    // the declaration is in the dependency, and the names are in the project
    let mut client: LspClient = start();
    let params: ReferenceParams = ReferenceParams {
        text_document_position: client.at(TABLE, "Deck = 2", 1),
        work_done_progress_params: Default::default(),
        partial_result_params: Default::default(),
        context: ReferenceContext {
            include_declaration: true,
        },
    };
    let locations: Vec<Location> = client.request::<References>(params).expect("locations");
    let files: Vec<String> = locations
        .iter()
        .map(|location: &Location| found(&client, location).0)
        .collect();
    assert_eq!(
        files,
        vec!["cards/schema/deck.pps", TABLE, TABLE, TABLE],
        "{locations:?}"
    );
}

#[test]
fn rename() {
    // a type of a dependency isn't renamed, since the project doesn't have every use of it
    let mut client: LspClient = start();
    let position = client.at(TABLE, "Deck = 2", 1);
    assert_eq!(
        client.request::<PrepareRenameRequest>(position.clone()),
        None
    );
    let params: RenameParams = RenameParams {
        text_document_position: position,
        new_name: "Pack".to_string(),
        work_done_progress_params: Default::default(),
    };
    assert_eq!(client.request::<Rename>(params), None);
}

/// Tells the server that `app/packet.yml` changed on disk.
fn config_changed(client: &mut LspClient) {
    let event: FileEvent = FileEvent::new(client.uri("app/packet.yml"), FileChangeType::CHANGED);
    client.notify::<DidChangeWatchedFiles>(DidChangeWatchedFilesParams {
        changes: vec![event],
    });
}

#[test]
fn config_file_changes() {
    let root: PathBuf = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("config_file_changes");
    for folder in ["app", "core"] {
        std::fs::create_dir_all(root.join(folder)).expect("a folder");
    }
    let mut client: LspClient = LspClient::start_with(root, ClientCapabilities::default());
    client.write("core/b.pps", "struct B {}\n");
    client.write(
        "app/a.pps",
        "import core.b.B;\n\nstruct A {\n    b: B;\n}\n",
    );
    client.write("app/packet.yml", "dependencies: []\n");
    client.open("app/a.pps");
    assert_ne!(client.diagnostics("app/a.pps"), Vec::default());

    // an error of the config file is at its place in the file
    client.write("app/packet.yml", "dependencies:\n  - mod: Core\n");
    config_changed(&mut client);
    let published = client.published("app/packet.yml").expect("diagnostics");
    assert_eq!(published.diagnostics.len(), 1, "{published:?}");
    assert_eq!(published.diagnostics[0].range.start.line, 1);

    // the dependency is listed
    let config: &str = "dependencies:\n  - mod: core\n    from:\n      path: ../core\n";
    client.write("app/packet.yml", config);
    config_changed(&mut client);
    assert_eq!(client.diagnostics("app/a.pps"), Vec::default());
}

/// Gets a new empty folder at the `path`.
fn new_folder(path: PathBuf) -> PathBuf {
    if path.exists() {
        std::fs::remove_dir_all(path.as_path()).expect("the old folder is removed");
    }
    std::fs::create_dir_all(path.as_path()).expect("a folder");
    path
}

/// Runs git with the `args` in the `folder`.
fn git(folder: &Path, args: &[&str]) {
    let user: [&str; 4] = ["-c", "user.name=test", "-c", "user.email=test@example.com"];
    let status = Command::new("git")
        .arg("-C")
        .arg(folder)
        .args(user)
        .args(args)
        .status()
        .expect("git runs");
    assert!(status.success(), "git {args:?}");
}

#[test]
fn git_dependency() {
    let root: PathBuf = new_folder(PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("git"));
    let home: PathBuf = new_folder(LspClient::packet_home(root.as_path()));
    for folder in ["app", "core"] {
        std::fs::create_dir(root.join(folder)).expect("a folder");
    }
    let mut client: LspClient = LspClient::start_with(root.clone(), ClientCapabilities::default());
    client.write("core/b.pps", "struct B {}\n");
    git(&root.join("core"), &["init", "--quiet"]);
    git(&root.join("core"), &["add", "--all"]);
    git(&root.join("core"), &["commit", "--quiet", "--message", "b"]);
    git(&root.join("core"), &["tag", "v1"]);
    let url: String = client.uri("core").to_string();
    client.write(
        "app/packet.yml",
        format!("dependencies:\n  - mod: core\n    from:\n      git: {url}\n      tag: v1\n")
            .as_str(),
    );
    client.write(
        "app/a.pps",
        "import core.b.B;\n\nstruct A {\n    b: B;\n}\n",
    );

    // the server doesn't fetch, and says what does
    client.open("app/a.pps");
    let published = client.published("app/packet.yml").expect("diagnostics");
    assert_eq!(published.diagnostics.len(), 1, "{published:?}");
    assert!(published.diagnostics[0].message.contains("packet check"));
    assert_eq!(home.read_dir().expect("the home").count(), 0);

    // the check fetches it, and the server rechecks automatically without any client message
    let status = Command::new(LspClient::packet_binary())
        .arg("check")
        .arg(root.join("app"))
        .env("PACKET_HOME", home.as_path())
        .status()
        .expect("the check runs");
    assert!(status.success());
    let published = client.wait_published("app/packet.yml");
    assert_eq!(published.diagnostics, Vec::default());
    let params: GotoDefinitionParams = GotoDefinitionParams {
        text_document_position_params: client.at("app/a.pps", "B;\n}", 0),
        work_done_progress_params: Default::default(),
        partial_result_params: Default::default(),
    };
    let Some(GotoDefinitionResponse::Scalar(location)) = client.request::<GotoDefinition>(params)
    else {
        panic!("expected one location");
    };
    assert!(location.uri.as_str().ends_with("/tag-v1/b.pps"));
}

#[test]
fn git_dependency_checked_on_request() {
    let root: PathBuf = new_folder(PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("git_req"));
    let home: PathBuf = new_folder(LspClient::packet_home(root.as_path()));
    for folder in ["app", "core"] {
        std::fs::create_dir(root.join(folder)).expect("a folder");
    }
    let mut client: LspClient = LspClient::start_with(root.clone(), ClientCapabilities::default());
    client.write("core/b.pps", "struct B {}\n");
    git(&root.join("core"), &["init", "--quiet"]);
    git(&root.join("core"), &["add", "--all"]);
    git(&root.join("core"), &["commit", "--quiet", "--message", "b"]);
    git(&root.join("core"), &["tag", "v1"]);
    let url: String = client.uri("core").to_string();
    client.write(
        "app/packet.yml",
        format!("dependencies:\n  - mod: core\n    from:\n      git: {url}\n      tag: v1\n")
            .as_str(),
    );
    client.write(
        "app/a.pps",
        "import core.b.B;\n\nstruct A {\n    b: B;\n}\n",
    );

    client.open("app/a.pps");
    let published = client.published("app/packet.yml").expect("diagnostics");
    assert_eq!(published.diagnostics.len(), 1, "{published:?}");

    // sending a request right after `packet check` rechecks before answering
    let status = Command::new(LspClient::packet_binary())
        .arg("check")
        .arg(root.join("app"))
        .env("PACKET_HOME", home.as_path())
        .status()
        .expect("the check runs");
    assert!(status.success());
    let params: GotoDefinitionParams = GotoDefinitionParams {
        text_document_position_params: client.at("app/a.pps", "B;\n}", 0),
        work_done_progress_params: Default::default(),
        partial_result_params: Default::default(),
    };
    let Some(GotoDefinitionResponse::Scalar(location)) = client.request::<GotoDefinition>(params)
    else {
        panic!("expected one location");
    };
    assert!(location.uri.as_str().ends_with("/tag-v1/b.pps"));
    let published = client.published("app/packet.yml").expect("diagnostics");
    assert_eq!(published.diagnostics, Vec::default());
}
