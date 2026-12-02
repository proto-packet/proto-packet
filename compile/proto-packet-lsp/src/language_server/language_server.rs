use crate::{LspError, SemanticTokenizer};
use lsp_server::{Connection, ErrorCode, IoThreads, Message};
use lsp_types::{
    CodeActionKind, CodeActionOptions, CodeActionProviderCapability, CompletionOptions, Diagnostic,
    HoverProviderCapability, OneOf, RenameOptions, SemanticTokensFullOptions,
    SemanticTokensOptions, SemanticTokensServerCapabilities, ServerCapabilities,
    TextDocumentSyncCapability, TextDocumentSyncKind, Uri, WorkDoneProgressOptions,
};
use proto_packet_link::LinkWarning;
use std::collections::HashMap;
use std::path::PathBuf;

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
pub struct LanguageServer {
    pub(super) connection: Connection,
    pub(super) files: HashMap<String, OpenFile>,
    pub(super) published: HashMap<String, FileDiagnostics>,
    pub(super) warnings: HashMap<PathBuf, Vec<LinkWarning>>,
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
    //! Construction

    /// Creates a new [LanguageServer] for the client of the `connection`.
    fn new(connection: Connection) -> Self {
        Self {
            connection,
            files: HashMap::default(),
            published: HashMap::default(),
            warnings: HashMap::default(),
            is_stale: false,
        }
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
    /// - The files are checked when no message is waiting, so a burst of changes is checked once.
    fn serve(mut self) -> Result<(), LspError> {
        let capabilities: serde_json::Value =
            serde_json::to_value(Self::capabilities()).map_err(LspError::protocol)?;
        self.connection
            .initialize(capabilities)
            .map_err(LspError::protocol)?;
        while let Ok(message) = self.connection.receiver.recv() {
            if self.is_shutdown(&message)? {
                return Ok(());
            }
            self.received(message)?;
            if self.is_stale && self.connection.receiver.is_empty() {
                self.check()?;
            }
        }
        Ok(())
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
