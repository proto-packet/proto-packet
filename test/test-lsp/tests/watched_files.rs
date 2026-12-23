use lsp_types::notification::DidChangeWatchedFiles;
use lsp_types::{
    ClientCapabilities, DidChangeWatchedFilesClientCapabilities, DidChangeWatchedFilesParams,
    DidChangeWatchedFilesRegistrationOptions, FileChangeType, FileEvent, FileSystemWatcher,
    GlobPattern, Registration, RegistrationParams, WorkspaceClientCapabilities,
};
use proto_packet_test_lsp::LspClient;
use serde_json::Value;
use std::path::PathBuf;

/// Gets a copy of the project in the folder with the `name`, which a test can write.
fn copy(name: &str) -> PathBuf {
    let root: PathBuf = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(name);
    LspClient::copy_project(root.as_path());
    root
}

/// Gets the capabilities of a client that registers the watchers of files as it runs.
fn watching() -> ClientCapabilities {
    ClientCapabilities {
        workspace: Some(WorkspaceClientCapabilities {
            did_change_watched_files: Some(DidChangeWatchedFilesClientCapabilities {
                dynamic_registration: Some(true),
                ..DidChangeWatchedFilesClientCapabilities::default()
            }),
            ..WorkspaceClientCapabilities::default()
        }),
        ..ClientCapabilities::default()
    }
}

/// Renames `Point` to `Spot` in `points.pps` on disk, and tells the server.
fn rename_point(client: &mut LspClient) {
    let text: String = client
        .text("points.pps")
        .replace("struct Point", "struct Spot");
    client.write("points.pps", text.as_str());
    let event: FileEvent = FileEvent::new(client.uri("points.pps"), FileChangeType::CHANGED);
    client.notify::<DidChangeWatchedFiles>(DidChangeWatchedFilesParams {
        changes: vec![event],
    });
}

#[test]
fn registration() {
    // a client that registers watchers as it runs is asked to watch the schema and config files
    let mut client: LspClient = LspClient::start_with(copy("registration"), watching());
    let params: Value = client.server_request("client/registerCapability");
    let params: RegistrationParams = serde_json::from_value(params).expect("registrations");
    let [registration]: [Registration; 1] =
        params.registrations.try_into().expect("one registration");
    assert_eq!(registration.method, "workspace/didChangeWatchedFiles");
    let options: Value = registration.register_options.expect("options");
    let options: DidChangeWatchedFilesRegistrationOptions =
        serde_json::from_value(options).expect("watchers");
    let expected: Vec<FileSystemWatcher> = ["**/*.pps", "**/packet.yml", "**/packet.yaml"]
        .into_iter()
        .map(|pattern: &str| FileSystemWatcher {
            glob_pattern: GlobPattern::String(pattern.to_string()),
            kind: None,
        })
        .collect();
    assert_eq!(options.watchers, expected);

    // a change on disk checks the open files again
    client.open("shapes.pps");
    assert_eq!(client.diagnostics("shapes.pps"), Vec::default());
    rename_point(&mut client);
    let diagnostics: usize = client.diagnostics("shapes.pps").len();
    assert_ne!(diagnostics, 0);
}

#[test]
fn no_registration() {
    // a client that can't register watchers isn't asked, but can still tell of a change
    let mut client: LspClient =
        LspClient::start_with(copy("no_registration"), ClientCapabilities::default());
    assert_eq!(client.server_requests(), Vec::<String>::default());
    client.open("shapes.pps");
    assert_eq!(client.diagnostics("shapes.pps"), Vec::default());
    rename_point(&mut client);
    assert_ne!(client.diagnostics("shapes.pps").len(), 0);
}
