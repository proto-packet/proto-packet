use crate::{LspError, ProjectIndex, SemanticTokenizer, uri_path};
use lsp_server::{Connection, ErrorCode, IoThreads, Message};
use lsp_types::notification::{Exit, Notification as _};
use lsp_types::{
    ClientCapabilities, CodeActionKind, CodeActionOptions, CodeActionProviderCapability,
    CompletionOptions, Diagnostic, FoldingRangeProviderCapability, HoverProviderCapability,
    InitializeParams, OneOf, RenameOptions, SemanticTokensFullOptions, SemanticTokensOptions,
    SemanticTokensServerCapabilities, ServerCapabilities, TextDocumentSyncCapability,
    TextDocumentSyncKind, Uri, WorkDoneProgressOptions,
};
use proto_packet_link::LinkWarning;
use proto_packet_tree::LinkedProject;
use std::cell::RefCell;
use std::collections::{BTreeSet, HashMap};
use std::path::PathBuf;
use std::rc::Rc;
use std::time::Duration;

/// The ProtoPacket language server.
///
/// # Note
/// - It reports the errors of the open schema files & of their projects, as the files are edited.
/// - It formats an open schema file, & outlines its types.
/// - It finds the declaration of a type & the names that name it, & renames it.
/// - It completes the names of types.
/// - It renames a field, a case or a call, & fixes an unknown type.
/// - It finds the types & the members of the projects of the open files by name.
/// - It strikes through the names of deprecated types, & colors names by what they name.
/// - It shows the docs of the built-in types, the keywords & the config names.
/// - It highlights the names of a type in a file, & folds the bodies, comments & imports.
/// - It checks the open files again when a schema file changes on disk.
pub struct LanguageServer {
    pub(super) connection: Connection,
    pub(super) client: ClientCapabilities,
    pub(super) workspace_roots: Vec<PathBuf>,
    pub(super) files: HashMap<String, OpenFile>,
    pub(super) published: HashMap<String, FileDiagnostics>,
    pub(super) warnings: HashMap<PathBuf, Vec<LinkWarning>>,
    pub(super) indexes: RefCell<HashMap<PathBuf, Rc<ProjectIndex>>>,
    pub(super) linked: RefCell<HashMap<PathBuf, Option<Rc<LinkedProject>>>>,
    pub(super) pending_dependencies: BTreeSet<PathBuf>,
    pub(super) is_stale: bool,
}

/// A schema file that is open in the editor.
#[derive(Clone, Debug)]
pub(super) struct OpenFile {
    pub(super) uri: Uri,
    pub(super) source: String,
    pub(super) version: i32,
}

/// The diagnostics of the file at the `uri`.
pub(super) type FileDiagnostics = (Uri, Vec<Diagnostic>);

/// The error of a request: its code & its message.
pub(super) type RequestError = (ErrorCode, String);

impl LanguageServer {
    //! Constants

    /// How long the client sends nothing before the changed files are checked.
    const IDLE: Duration = Duration::from_millis(100);

    /// How often the server checks if an unfetched git dependency has been fetched.
    const DEPENDENCY_POLL: Duration = Duration::from_millis(250);
}

impl LanguageServer {
    //! Construction

    /// Creates a new [LanguageServer] for the client of the `connection`.
    fn new(connection: Connection) -> Self {
        Self {
            connection,
            client: ClientCapabilities::default(),
            workspace_roots: Vec::default(),
            files: HashMap::default(),
            published: HashMap::default(),
            warnings: HashMap::default(),
            indexes: RefCell::default(),
            linked: RefCell::default(),
            pending_dependencies: BTreeSet::default(),
            is_stale: false,
        }
    }

    /// Marks the open files stale and clears cached project indexes.
    pub(super) fn mark_stale(&mut self) {
        self.is_stale = true;
        self.indexes.borrow_mut().clear();
        self.linked.borrow_mut().clear();
    }

    /// Checks if any unfetched git dependency has been fetched to its cache folder.
    #[must_use]
    pub(super) fn has_fetched_dependencies(&self) -> bool {
        self.pending_dependencies
            .iter()
            .any(|folder: &PathBuf| folder.is_dir())
    }
}

impl LanguageServer {
    //! Serve

    /// Serves the client on the standard input & output, until the client ends the session.
    pub fn serve_stdio() -> Result<(), LspError> {
        let (connection, io_threads): (Connection, IoThreads) = Connection::stdio();
        Self::new(connection).serve()?;
        io_threads.join().map_err(LspError::connection)
    }

    /// Serves the client, until the client ends the session.
    ///
    /// # Note
    /// - The client sends the whole text of a file on each change.
    /// - The changed files are checked before a request, or once the client is idle. (see [Self::IDLE])
    /// - So a burst of changes is checked once.
    fn serve(mut self) -> Result<(), LspError> {
        let capabilities: serde_json::Value =
            serde_json::to_value(Self::capabilities()).map_err(LspError::protocol)?;
        let params: serde_json::Value = self
            .connection
            .initialize(capabilities)
            .map_err(LspError::protocol)?;
        let params: InitializeParams =
            serde_json::from_value(params).map_err(LspError::protocol)?;
        self.workspace_roots = workspace_roots(&params);
        self.client = params.capabilities;
        self.watch_schema_files()?;
        while let Some(message) = self.next_message()? {
            if self.is_shutdown(&message)? {
                return Ok(());
            }
            if is_exit(&message) {
                return Err(LspError::protocol("exit received before shutdown"));
            }
            self.received(message)?;
        }
        Ok(())
    }

    /// Waits for the next message of the client, checks changed files once idle, & rechecks when
    /// an unfetched git dependency appears in the cache.
    ///
    /// Returns `None` when the client is gone.
    fn next_message(&mut self) -> Result<Option<Message>, LspError> {
        loop {
            let timeout: Option<Duration> = if self.is_stale {
                Some(Self::IDLE)
            } else if !self.pending_dependencies.is_empty() {
                Some(Self::DEPENDENCY_POLL)
            } else {
                None
            };
            let Some(timeout) = timeout else {
                return Ok(self.connection.receiver.recv().ok());
            };
            match self.connection.receiver.recv_timeout(timeout) {
                Ok(message) => return Ok(Some(message)),
                Err(error) if error.is_timeout() => {
                    if self.is_stale {
                        self.check()?;
                    } else if self.has_fetched_dependencies() {
                        self.mark_stale();
                        self.check()?;
                    }
                }
                Err(_) => return Ok(None),
            }
        }
    }

    /// Gets the capabilities of the server: the requests it answers.
    fn capabilities() -> ServerCapabilities {
        ServerCapabilities {
            text_document_sync: Some(TextDocumentSyncCapability::Kind(TextDocumentSyncKind::FULL)),
            document_formatting_provider: Some(OneOf::Left(true)),
            definition_provider: Some(OneOf::Left(true)),
            hover_provider: Some(HoverProviderCapability::Simple(true)),
            references_provider: Some(OneOf::Left(true)),
            rename_provider: Some(OneOf::Right(RenameOptions {
                prepare_provider: Some(true),
                work_done_progress_options: WorkDoneProgressOptions::default(),
            })),
            completion_provider: Some(CompletionOptions {
                trigger_characters: Some(vec![".".to_string()]),
                ..CompletionOptions::default()
            }),
            document_symbol_provider: Some(OneOf::Left(true)),
            document_highlight_provider: Some(OneOf::Left(true)),
            folding_range_provider: Some(FoldingRangeProviderCapability::Simple(true)),
            code_action_provider: Some(CodeActionProviderCapability::Options(CodeActionOptions {
                code_action_kinds: Some(vec![
                    CodeActionKind::QUICKFIX,
                    CodeActionKind::SOURCE_ORGANIZE_IMPORTS,
                ]),
                ..CodeActionOptions::default()
            })),
            semantic_tokens_provider: Some(SemanticTokensServerCapabilities::from(
                SemanticTokensOptions {
                    legend: SemanticTokenizer::legend(),
                    full: Some(SemanticTokensFullOptions::Bool(true)),
                    ..SemanticTokensOptions::default()
                },
            )),
            workspace_symbol_provider: Some(OneOf::Left(true)),
            ..ServerCapabilities::default()
        }
    }

    /// Checks if the `message` is the request that shuts the server down, & answers it if it is.
    fn is_shutdown(&self, message: &Message) -> Result<bool, LspError> {
        match message {
            Message::Request(request) => self
                .connection
                .handle_shutdown(request)
                .map_err(LspError::protocol),
            Message::Notification(_) | Message::Response(_) => Ok(false),
        }
    }
}

/// Checks if the `message` is the `exit` notification.
fn is_exit(message: &Message) -> bool {
    matches!(message, Message::Notification(notification) if notification.method == Exit::METHOD)
}

/// Extracts workspace root folders from the initialization `params`.
#[allow(deprecated)]
fn workspace_roots(params: &InitializeParams) -> Vec<PathBuf> {
    if let Some(folders) = &params.workspace_folders {
        let roots: Vec<PathBuf> = folders
            .iter()
            .filter_map(|folder| uri_path(&folder.uri))
            .collect();
        if !roots.is_empty() {
            return roots;
        }
    }
    params
        .root_uri
        .as_ref()
        .and_then(uri_path)
        .into_iter()
        .collect()
}
