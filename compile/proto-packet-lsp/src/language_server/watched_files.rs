use crate::LspError;
use crate::language_server::LanguageServer;
use lsp_server::{Message, Request, RequestId};
use lsp_types::notification::{DidChangeWatchedFiles, Notification};
use lsp_types::request::{RegisterCapability, Request as RequestType};
use lsp_types::{
    DidChangeWatchedFilesClientCapabilities, DidChangeWatchedFilesRegistrationOptions,
    FileSystemWatcher, GlobPattern, Registration, RegistrationParams,
};
use proto_packet_compile::{ProjectConfig, ProjectReader};

impl LanguageServer {
    //! Watched Files

    /// The ID of the registration that watches the schema files, and of the request that registers
    /// it.
    const WATCH_ID: &'static str = "watch-schema-files";

    /// Asks the client to tell the server when a schema file or a config file changes on disk.
    ///
    /// # Note
    /// - A file can change outside the editor. (ex: a `git checkout`)
    /// - A client that can't register it as it runs may still tell. (ex: one set by its plugin)
    pub(super) fn watch_schema_files(&self) -> Result<(), LspError> {
        if !self.can_register_watchers() {
            return Ok(());
        }
        let schema_files: String = format!("**/*.{}", ProjectReader::SCHEMA_EXTENSION);
        let config_files = ProjectConfig::FILE_NAMES
            .iter()
            .map(|name: &&str| format!("**/{name}"));
        let options: DidChangeWatchedFilesRegistrationOptions =
            DidChangeWatchedFilesRegistrationOptions {
                watchers: std::iter::once(schema_files)
                    .chain(config_files)
                    .map(|pattern: String| FileSystemWatcher {
                        glob_pattern: GlobPattern::String(pattern),
                        kind: None,
                    })
                    .collect(),
            };
        let registration: Registration = Registration {
            id: Self::WATCH_ID.to_string(),
            method: DidChangeWatchedFiles::METHOD.to_string(),
            register_options: Some(serde_json::to_value(options).map_err(LspError::protocol)?),
        };
        let params: RegistrationParams = RegistrationParams {
            registrations: vec![registration],
        };
        let id: RequestId = RequestId::from(Self::WATCH_ID.to_string());
        let request: Request = Request::new(id, RegisterCapability::METHOD.to_string(), params);
        self.send(Message::Request(request))
    }

    /// Checks if the client can register the watchers of files as it runs.
    fn can_register_watchers(&self) -> bool {
        self.client
            .workspace
            .as_ref()
            .and_then(|workspace| workspace.did_change_watched_files.as_ref())
            .and_then(|watched: &DidChangeWatchedFilesClientCapabilities| {
                watched.dynamic_registration
            })
            .unwrap_or(false)
    }

    /// Makes the files stale, since a schema file or a config file changed on disk.
    pub(super) fn watched_files_changed(&mut self) {
        self.mark_stale();
    }
}
