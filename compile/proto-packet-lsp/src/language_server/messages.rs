use crate::language_server::{LanguageServer, OpenFile, RequestError};
use crate::{LspError, uri_key};
use lsp_server::{ErrorCode, Message, Notification, Request, RequestId, Response};
use lsp_types::notification::{
    DidChangeTextDocument, DidChangeWatchedFiles, DidCloseTextDocument, DidOpenTextDocument,
    Notification as NotificationType,
};
use lsp_types::request::{
    CodeActionRequest, Completion, DocumentHighlightRequest, DocumentSymbolRequest,
    FoldingRangeRequest, Formatting, GotoDefinition, HoverRequest, PrepareRenameRequest,
    References, Rename, Request as RequestType, SemanticTokensFullRequest, WorkspaceSymbolRequest,
};
use lsp_types::{
    DidChangeTextDocumentParams, DidCloseTextDocumentParams, DidOpenTextDocumentParams,
    TextDocumentItem,
};

impl LanguageServer {
    //! Messages

    /// Handles the `message` of the client.
    ///
    /// # Note
    /// - A response is ignored, since the server only asks the client to watch the schema files.
    /// - The changed files are checked before a request, so it sees their warnings. (ex: a code action)
    pub(super) fn received(&mut self, message: Message) -> Result<(), LspError> {
        match message {
            Message::Request(request) => {
                if !self.is_stale && self.has_fetched_dependencies() {
                    self.mark_stale();
                }
                if self.is_stale {
                    self.check()?;
                }
                self.requested(request)
            }
            Message::Notification(notification) => self.notified(notification),
            Message::Response(_) => Ok(()),
        }
    }

    /// Sends the `message` to the client.
    pub(super) fn send(&self, message: Message) -> Result<(), LspError> {
        self.connection
            .sender
            .send(message)
            .map_err(LspError::connection)
    }
}

impl LanguageServer {
    //! Requests

    /// Handles the `request` of the client.
    ///
    /// # Note
    /// - A request for a method the server doesn't have gets an error.
    fn requested(&self, request: Request) -> Result<(), LspError> {
        match request.method.as_str() {
            Formatting::METHOD => self.respond::<Formatting>(request, Self::format),
            GotoDefinition::METHOD => self.respond::<GotoDefinition>(request, Self::definition),
            HoverRequest::METHOD => self.respond::<HoverRequest>(request, Self::hover),
            References::METHOD => self.respond::<References>(request, Self::references),
            PrepareRenameRequest::METHOD => {
                self.respond::<PrepareRenameRequest>(request, Self::prepare_rename)
            }
            Rename::METHOD => self.try_respond::<Rename, _>(request, Self::rename),
            Completion::METHOD => self.respond::<Completion>(request, Self::complete),
            CodeActionRequest::METHOD => {
                self.respond::<CodeActionRequest>(request, Self::code_actions)
            }
            WorkspaceSymbolRequest::METHOD => {
                self.respond::<WorkspaceSymbolRequest>(request, Self::symbols)
            }
            SemanticTokensFullRequest::METHOD => {
                self.respond::<SemanticTokensFullRequest>(request, Self::semantic_tokens)
            }
            DocumentSymbolRequest::METHOD => {
                self.respond::<DocumentSymbolRequest>(request, Self::outline)
            }
            DocumentHighlightRequest::METHOD => {
                self.respond::<DocumentHighlightRequest>(request, Self::highlights)
            }
            FoldingRangeRequest::METHOD => {
                self.respond::<FoldingRangeRequest>(request, Self::folding_ranges)
            }
            _ => self.respond_unknown(request),
        }
    }

    /// Responds to the `request` of the type `R` with the result of the `handle` function.
    fn respond<R>(
        &self,
        request: Request,
        handle: fn(&Self, R::Params) -> R::Result,
    ) -> Result<(), LspError>
    where
        R: RequestType,
    {
        self.try_respond::<R, _>(request, |server: &Self, params: R::Params| {
            Ok(handle(server, params))
        })
    }

    /// Responds to the `request` of the type `R` with the result of the `handle` function.
    ///
    /// # Note
    /// - An error of the `handle` function is the error of the response.
    fn try_respond<R, F>(&self, request: Request, handle: F) -> Result<(), LspError>
    where
        R: RequestType,
        F: FnOnce(&Self, R::Params) -> Result<R::Result, RequestError>,
    {
        let id: RequestId = request.id;
        let params: R::Params = match serde_json::from_value(request.params) {
            Ok(params) => params,
            Err(error) => {
                let response: Response = Response::new_err(
                    id,
                    ErrorCode::InvalidParams as i32,
                    format!("invalid params: {error}"),
                );
                return self.send(Message::Response(response));
            }
        };
        let response: Response = match handle(self, params) {
            Ok(result) => Response::new_ok(id, result),
            Err((code, message)) => Response::new_err(id, code as i32, message),
        };
        self.send(Message::Response(response))
    }

    /// Responds to the `request` for a method the server doesn't have with an error.
    fn respond_unknown(&self, request: Request) -> Result<(), LspError> {
        let response: Response = Response::new_err(
            request.id,
            ErrorCode::MethodNotFound as i32,
            format!("unknown method: {}", request.method),
        );
        self.send(Message::Response(response))
    }
}

impl LanguageServer {
    //! Notifications

    /// Handles the `notification` of the client.
    ///
    /// # Note
    /// - An open file is kept until it is closed, and any change makes the files stale.
    /// - So does a change of a schema file on disk.
    /// - Any other notification is ignored, as the protocol allows.
    fn notified(&mut self, notification: Notification) -> Result<(), LspError> {
        match notification.method.as_str() {
            DidOpenTextDocument::METHOD => {
                if let Some(params) = self.params::<DidOpenTextDocument>(notification) {
                    self.opened(params);
                }
            }
            DidChangeTextDocument::METHOD => {
                if let Some(params) = self.params::<DidChangeTextDocument>(notification) {
                    self.changed(params);
                }
            }
            DidCloseTextDocument::METHOD => {
                if let Some(params) = self.params::<DidCloseTextDocument>(notification) {
                    self.closed(params);
                }
            }
            DidChangeWatchedFiles::METHOD => self.watched_files_changed(),
            _ => {}
        }
        Ok(())
    }

    /// Gets the params of the `notification` with the type `N`.
    fn params<N>(&self, notification: Notification) -> Option<N::Params>
    where
        N: NotificationType,
    {
        serde_json::from_value(notification.params).ok()
    }

    /// Keeps the file that the `params` open.
    fn opened(&mut self, params: DidOpenTextDocumentParams) {
        let document: TextDocumentItem = params.text_document;
        self.keep(OpenFile {
            uri: document.uri,
            source: document.text,
            version: document.version,
        });
    }

    /// Keeps the last change of the file that the `params` change, which is its whole text.
    fn changed(&mut self, params: DidChangeTextDocumentParams) {
        if let Some(change) = params.content_changes.into_iter().last() {
            self.keep(OpenFile {
                uri: params.text_document.uri,
                source: change.text,
                version: params.text_document.version,
            });
        }
    }

    /// Forgets the file that the `params` close.
    fn closed(&mut self, params: DidCloseTextDocumentParams) {
        self.files.remove(&uri_key(&params.text_document.uri));
        self.mark_stale();
    }

    /// Keeps the open `file`, in place of what it was.
    fn keep(&mut self, file: OpenFile) {
        self.files.insert(uri_key(&file.uri), file);
        self.mark_stale();
    }
}
