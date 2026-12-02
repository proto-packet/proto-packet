use crate::{
    Definition, DefinitionFinder, ImportOrganizer, IndexedFile, LayoutTable, LineIndex, LspError,
    MemberRenamer, OutlineBuilder, ProjectChecker, ProjectIndex, QuickFix, QuickFixer, Reference,
    ReferenceFinder, RootFinder, SchemaFileChecker, SemanticTokenizer, SymbolFinder, TypeCompleter,
    WarningFinder, path_uri, uri_path,
};
use lex::lexer::Span;
use lsp_server::{Connection, ErrorCode, IoThreads, Message, Notification, Request, Response};
use lsp_types::notification::{
    DidChangeTextDocument, DidCloseTextDocument, DidOpenTextDocument,
    Notification as NotificationType, PublishDiagnostics,
};
use lsp_types::request::{
    CodeActionRequest, Completion, DocumentSymbolRequest, Formatting, GotoDefinition, HoverRequest,
    PrepareRenameRequest, References, Rename, Request as RequestType, SemanticTokensFullRequest,
    WorkspaceSymbolRequest,
};
use lsp_types::{
    AnnotatedTextEdit, CodeAction, CodeActionKind, CodeActionOptions, CodeActionOrCommand,
    CodeActionProviderCapability, CompletionOptions, CompletionResponse, Diagnostic,
    DidChangeTextDocumentParams, DidCloseTextDocumentParams, DidOpenTextDocumentParams,
    DocumentChanges, DocumentSymbolResponse, GotoDefinitionResponse, Hover, HoverContents,
    HoverProviderCapability, Location, MarkupContent, MarkupKind, OneOf,
    OptionalVersionedTextDocumentIdentifier, Position, PrepareRenameResponse,
    PublishDiagnosticsParams, RenameOptions, SemanticToken, SemanticTokens,
    SemanticTokensFullOptions, SemanticTokensOptions, SemanticTokensResult,
    SemanticTokensServerCapabilities, ServerCapabilities, TextDocumentEdit, TextDocumentIdentifier,
    TextDocumentItem, TextDocumentPositionParams, TextDocumentSyncCapability, TextDocumentSyncKind,
    TextEdit, Uri, WorkDoneProgressOptions, WorkspaceEdit, WorkspaceSymbolResponse,
};
use proto_packet_compile::{CompileError, FileWarnings};
use proto_packet_gen::GenError;
use proto_packet_link::LinkWarning;
use proto_packet_parse::{SchemaFileTree, SchemaFormatter, TypeDecTree};
use proto_packet_tree::{LinkedProject, SchemaFile};
use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::{Path, PathBuf};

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
    connection: Connection,
    files: HashMap<String, OpenFile>,
    published: HashMap<String, FileDiagnostics>,
    warnings: HashMap<PathBuf, Vec<LinkWarning>>,
    is_stale: bool,
}

/// A schema file that is open in the editor.
#[derive(Clone, Debug)]
struct OpenFile {
    uri: Uri,
    source: String,
    version: i32,
}

/// The diagnostics of the file at the `uri`.
type FileDiagnostics = (Uri, Vec<Diagnostic>);

/// The error of a request: its code & its message.
type RequestError = (ErrorCode, String);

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
        let capabilities: ServerCapabilities = ServerCapabilities {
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
        };
        let capabilities: serde_json::Value =
            serde_json::to_value(capabilities).map_err(LspError::protocol)?;
        self.connection
            .initialize(capabilities)
            .map_err(LspError::protocol)?;
        while let Ok(message) = self.connection.receiver.recv() {
            match message {
                Message::Request(request) => {
                    if self
                        .connection
                        .handle_shutdown(&request)
                        .map_err(LspError::protocol)?
                    {
                        return Ok(());
                    }
                    self.requested(request)?;
                }
                Message::Notification(notification) => self.notified(notification)?,
                Message::Response(_) => {}
            }
            if self.is_stale && self.connection.receiver.is_empty() {
                self.check()?;
                self.is_stale = false;
            }
        }
        Ok(())
    }
}

impl LanguageServer {
    //! Handle

    /// Handles the `request` of the client.
    ///
    /// # Note
    /// - A request for a method the server doesn't have gets an error.
    fn requested(&self, request: Request) -> Result<(), LspError> {
        match request.method.as_str() {
            Formatting::METHOD => self.respond::<Formatting>(request, |server, params| {
                Ok(server.format(&params.text_document.uri))
            }),
            GotoDefinition::METHOD => self.respond::<GotoDefinition>(request, |server, params| {
                Ok(server.go_to_definition(&params.text_document_position_params))
            }),
            HoverRequest::METHOD => self.respond::<HoverRequest>(request, |server, params| {
                Ok(server.hover(&params.text_document_position_params))
            }),
            References::METHOD => self.respond::<References>(request, |server, params| {
                Ok(server.references(
                    &params.text_document_position,
                    params.context.include_declaration,
                ))
            }),
            PrepareRenameRequest::METHOD => self
                .respond::<PrepareRenameRequest>(request, |server, params| {
                    Ok(server.prepare_rename(&params))
                }),
            Rename::METHOD => self.respond::<Rename>(request, |server, params| {
                server.rename(&params.text_document_position, params.new_name.as_str())
            }),
            Completion::METHOD => self.respond::<Completion>(request, |server, params| {
                Ok(server.complete(&params.text_document_position))
            }),
            CodeActionRequest::METHOD => {
                self.respond::<CodeActionRequest>(request, |server, params| {
                    Ok(server.code_actions(
                        &params.text_document.uri,
                        params.range,
                        params.context.only.as_deref(),
                    ))
                })
            }
            WorkspaceSymbolRequest::METHOD => self
                .respond::<WorkspaceSymbolRequest>(request, |server, params| {
                    Ok(server.symbols(params.query.as_str()))
                }),
            SemanticTokensFullRequest::METHOD => self
                .respond::<SemanticTokensFullRequest>(request, |server, params| {
                    Ok(server.semantic_tokens(&params.text_document.uri))
                }),
            DocumentSymbolRequest::METHOD => self
                .respond::<DocumentSymbolRequest>(request, |server, params| {
                    Ok(server.outline(&params.text_document.uri))
                }),
            _ => {
                let response: Response = Response::new_err(
                    request.id,
                    ErrorCode::MethodNotFound as i32,
                    format!("unknown method: {}", request.method),
                );
                self.send(Message::Response(response))
            }
        }
    }

    /// Responds to the `request` of the type `R` with the result of the `handle` function.
    fn respond<R>(
        &self,
        request: Request,
        handle: impl FnOnce(&Self, R::Params) -> Result<R::Result, RequestError>,
    ) -> Result<(), LspError>
    where
        R: RequestType,
    {
        let (id, params) = request.extract(R::METHOD).map_err(LspError::protocol)?;
        let response: Response = match handle(self, params) {
            Ok(result) => Response::new_ok(id, result),
            Err((code, message)) => Response::new_err(id, code as i32, message),
        };
        self.send(Message::Response(response))
    }

    /// Handles the `notification` of the client.
    ///
    /// # Note
    /// - An open file is kept until it is closed.
    /// - Any other notification is ignored, as the protocol allows.
    fn notified(&mut self, notification: Notification) -> Result<(), LspError> {
        match notification.method.as_str() {
            DidOpenTextDocument::METHOD => {
                let params: DidOpenTextDocumentParams =
                    self.params::<DidOpenTextDocument>(notification)?;
                let document: TextDocumentItem = params.text_document;
                self.open(document.uri, document.text, document.version);
            }
            DidChangeTextDocument::METHOD => {
                let params: DidChangeTextDocumentParams =
                    self.params::<DidChangeTextDocument>(notification)?;
                if let Some(change) = params.content_changes.into_iter().last() {
                    self.open(
                        params.text_document.uri,
                        change.text,
                        params.text_document.version,
                    );
                }
            }
            DidCloseTextDocument::METHOD => {
                let params: DidCloseTextDocumentParams =
                    self.params::<DidCloseTextDocument>(notification)?;
                self.files.remove(params.text_document.uri.as_str());
                self.is_stale = true;
            }
            _ => {}
        }
        Ok(())
    }

    /// Keeps the `source` of the open file at the `uri` with the `version`.
    fn open(&mut self, uri: Uri, source: String, version: i32) {
        let file: OpenFile = OpenFile {
            uri,
            source,
            version,
        };
        self.files.insert(file.uri.as_str().to_string(), file);
        self.is_stale = true;
    }

    /// Gets the params of the `notification` with the type `N`.
    fn params<N>(&self, notification: Notification) -> Result<N::Params, LspError>
    where
        N: NotificationType,
    {
        notification.extract(N::METHOD).map_err(LspError::protocol)
    }
}

impl LanguageServer {
    //! Index

    /// Gets the source of each open file, by its path.
    fn sources(&self) -> HashMap<PathBuf, &str> {
        self.files
            .values()
            .filter_map(|file: &OpenFile| Some((uri_path(&file.uri)?, file.source.as_str())))
            .collect()
    }

    /// Gets the path of the open file at the `position`, the offset in it & its project index.
    fn index(
        &self,
        position: &TextDocumentPositionParams,
    ) -> Option<(PathBuf, usize, ProjectIndex)> {
        let file: &OpenFile = self.files.get(position.text_document.uri.as_str())?;
        let path: PathBuf = uri_path(&file.uri)?;
        let offset: usize = LineIndex::new(file.source.as_str()).offset(position.position);
        let index: ProjectIndex = ProjectIndex::new(path.as_path(), &self.sources());
        Some((path, offset, index))
    }

    /// Gets the location of the `span` in the `file`.
    fn location(&self, file: &IndexedFile, span: Span) -> Option<Location> {
        let uri: Uri = path_uri(file.path())?;
        Some(Location::new(
            uri,
            LineIndex::new(file.source()).range(span),
        ))
    }
}

impl LanguageServer {
    //! Definitions

    /// Finds the declaration of the type at the `position`.
    ///
    /// # Note
    /// - Only a name in an open file has a declaration.
    fn definition(&self, position: &TextDocumentPositionParams) -> Option<Definition> {
        let (path, offset, index): (PathBuf, usize, ProjectIndex) = self.index(position)?;
        DefinitionFinder::new(&index).find(path.as_path(), offset)
    }

    /// Gets the location of the declaration of the type at the `position`.
    fn go_to_definition(
        &self,
        position: &TextDocumentPositionParams,
    ) -> Option<GotoDefinitionResponse> {
        let definition: Definition = self.definition(position)?;
        let uri: Uri = path_uri(definition.path())?;
        let range: lsp_types::Range =
            LineIndex::new(definition.source()).range(definition.type_name());
        Some(GotoDefinitionResponse::Scalar(Location::new(uri, range)))
    }

    /// Gets the hover of the name at the `position`, which is the declaration of its type.
    ///
    /// # Note
    /// - A struct also has its layout, when its project links. (see [LayoutTable])
    fn hover(&self, position: &TextDocumentPositionParams) -> Option<Hover> {
        let file: &OpenFile = self.files.get(position.text_document.uri.as_str())?;
        let (path, offset, index): (PathBuf, usize, ProjectIndex) = self.index(position)?;
        let definition: Definition = DefinitionFinder::new(&index).find(path.as_path(), offset)?;
        let mut value: String = format!("```pps\n{}\n```", definition.declaration());
        if let Some(table) = self.layout_table(&index, path.as_path(), offset) {
            value.push_str("\n\n");
            value.push_str(table.as_str());
        }
        Some(Hover {
            contents: HoverContents::Markup(MarkupContent {
                kind: MarkupKind::Markdown,
                value,
            }),
            range: Some(LineIndex::new(file.source.as_str()).range(definition.name())),
        })
    }

    /// Gets the layout table of the struct at the byte `offset` of the schema file at the `path`.
    ///
    /// There is no table for any other type, or when the project doesn't link.
    fn layout_table(&self, index: &ProjectIndex, path: &Path, offset: usize) -> Option<String> {
        let (_, qualified): (Span, String) = index.file(path)?.target_at(offset)?;
        let (_, TypeDecTree::Struct(_)) = index.declaration(qualified.as_str())? else {
            return None;
        };
        let sources: HashMap<PathBuf, &str> = self.sources();
        let project: LinkedProject = ProjectChecker::new(&sources).link_root(index.root()).ok()?;
        LayoutTable::new(&project).markdown(qualified.as_str())
    }
}

impl LanguageServer {
    //! References

    /// Gets the location of each name that names the type at the `position`.
    ///
    /// The declaration is a location too when it `is_declaration_included`.
    fn references(
        &self,
        position: &TextDocumentPositionParams,
        is_declaration_included: bool,
    ) -> Option<Vec<Location>> {
        let (path, offset, index): (PathBuf, usize, ProjectIndex) = self.index(position)?;
        let (_, qualified): (Span, String) = index.file(path.as_path())?.target_at(offset)?;
        let locations: Vec<Location> = ReferenceFinder::new(&index)
            .find(qualified.as_str())
            .into_iter()
            .filter(|reference: &Reference<'_>| {
                is_declaration_included || !reference.is_declaration()
            })
            .filter_map(|reference: Reference<'_>| {
                self.location(reference.file(), reference.span())
            })
            .collect();
        Some(locations)
    }
}

impl LanguageServer {
    //! Rename

    /// Gets the range of the name at the `position` that a rename replaces.
    ///
    /// # Note
    /// - A built-in type, a type the project doesn't declare & an import alias have no range.
    /// - So they can't be renamed.
    /// - A field, a case or a call is renamed where it is declared. (see [MemberRenamer])
    fn prepare_rename(
        &self,
        position: &TextDocumentPositionParams,
    ) -> Option<PrepareRenameResponse> {
        let (path, offset, index): (PathBuf, usize, ProjectIndex) = self.index(position)?;
        let file: &IndexedFile = index.file(path.as_path())?;
        let rename: Span = match file.target_at(offset) {
            Some((_, qualified)) => {
                index.declaration(qualified.as_str())?;
                let contains =
                    |span: Span| span.offset() as usize <= offset && offset <= span.end() as usize;
                ReferenceFinder::new(&index)
                    .find(qualified.as_str())
                    .into_iter()
                    .find(|reference: &Reference<'_>| {
                        reference.file().path() == path && contains(reference.span())
                    })?
                    .rename()?
            }
            None => MemberRenamer::new(file).name_at(offset)?,
        };
        let range: lsp_types::Range = LineIndex::new(file.source()).range(rename);
        Some(PrepareRenameResponse::Range(range))
    }

    /// Gets the edits that rename the type or member at the `position` to the `new_name`.
    ///
    /// # Note
    /// - A type is renamed in each schema file of its project.
    /// - The name of an import is renamed, but its alias & the names that use the alias stay.
    ///
    /// # Errors
    /// Returns an error if it can't be renamed.
    /// (see [ReferenceFinder::rename] & [MemberRenamer::rename])
    fn rename(
        &self,
        position: &TextDocumentPositionParams,
        new_name: &str,
    ) -> Result<Option<WorkspaceEdit>, RequestError> {
        let failed = |message: String| (ErrorCode::RequestFailed, message);
        let Some((path, offset, index)) = self.index(position) else {
            return Ok(None);
        };
        let Some(file) = index.file(path.as_path()) else {
            return Ok(None);
        };
        let spans: Vec<(&IndexedFile, Span)> = match file.target_at(offset) {
            Some((_, qualified)) => ReferenceFinder::new(&index)
                .rename(qualified.as_str(), new_name)
                .map_err(failed)?
                .into_iter()
                .filter_map(|reference: Reference<'_>| {
                    Some((reference.file(), reference.rename()?))
                })
                .collect(),
            None => match MemberRenamer::new(file)
                .rename(offset, new_name)
                .map_err(failed)?
            {
                Some(span) => vec![(file, span)],
                None => return Ok(None),
            },
        };
        let edits: Vec<(&IndexedFile, TextEdit)> = spans
            .into_iter()
            .map(|(file, span): (&IndexedFile, Span)| {
                let range: lsp_types::Range = LineIndex::new(file.source()).range(span);
                (file, TextEdit::new(range, new_name.to_string()))
            })
            .collect();
        Ok(Some(self.workspace_edit(edits)))
    }

    /// Creates the workspace edit of the `edits` of the schema files.
    ///
    /// # Note
    /// - The edits of an open file are of its version.
    fn workspace_edit(&self, edits: Vec<(&IndexedFile, TextEdit)>) -> WorkspaceEdit {
        let mut files: BTreeMap<&Path, Vec<OneOf<TextEdit, AnnotatedTextEdit>>> =
            BTreeMap::default();
        for (file, edit) in edits {
            files
                .entry(file.path())
                .or_default()
                .push(OneOf::Left(edit));
        }
        let changes: Vec<TextDocumentEdit> = files
            .into_iter()
            .filter_map(|(path, edits)| {
                let uri: Uri = path_uri(path)?;
                let version: Option<i32> = self
                    .files
                    .get(uri.as_str())
                    .map(|open: &OpenFile| open.version);
                Some(TextDocumentEdit {
                    text_document: OptionalVersionedTextDocumentIdentifier { uri, version },
                    edits,
                })
            })
            .collect();
        WorkspaceEdit {
            document_changes: Some(DocumentChanges::Edits(changes)),
            ..WorkspaceEdit::default()
        }
    }
}

impl LanguageServer {
    //! Code Actions

    /// Gets the quick fixes in the `range` of the open file at the `uri`, & its import organizing.
    ///
    /// # Note
    /// - A fix is of an error or a warning. (see [QuickFixer] & [ImportOrganizer])
    /// - Only the actions of the kinds in `only` are given, when it is given.
    fn code_actions(
        &self,
        uri: &Uri,
        range: lsp_types::Range,
        only: Option<&[CodeActionKind]>,
    ) -> Option<Vec<CodeActionOrCommand>> {
        let position: TextDocumentPositionParams =
            TextDocumentPositionParams::new(TextDocumentIdentifier::new(uri.clone()), range.start);
        let (path, start, index): (PathBuf, usize, ProjectIndex) = self.index(&position)?;
        let file: &IndexedFile = index.file(path.as_path())?;
        let end: usize = LineIndex::new(file.source()).offset(range.end).max(start);
        let span: Span = Span::new(start as u32, (end - start) as u32);
        let warnings: &[LinkWarning] = file_warnings(&self.warnings, path.as_path());
        let mut actions: Vec<CodeAction> = QuickFixer::new(&index, warnings)
            .fixes(path.as_path(), span)
            .into_iter()
            .map(|fix: QuickFix| CodeAction {
                title: fix.title().to_string(),
                kind: Some(CodeActionKind::QUICKFIX),
                edit: Some(self.workspace_edit(vec![(file, fix.edit().clone())])),
                is_preferred: Some(fix.is_preferred()),
                ..CodeAction::default()
            })
            .collect();
        if let Some(edit) = ImportOrganizer::new(&index, warnings).organize(path.as_path()) {
            actions.push(CodeAction {
                title: "Organize imports".to_string(),
                kind: Some(CodeActionKind::SOURCE_ORGANIZE_IMPORTS),
                edit: Some(self.workspace_edit(vec![(file, edit)])),
                ..CodeAction::default()
            });
        }
        let is_wanted = |action: &CodeAction| match (only, &action.kind) {
            (Some(only), Some(kind)) => only.iter().any(|wanted: &CodeActionKind| {
                kind.as_str() == wanted.as_str()
                    || kind
                        .as_str()
                        .starts_with(format!("{}.", wanted.as_str()).as_str())
            }),
            _ => true,
        };
        Some(
            actions
                .into_iter()
                .filter(is_wanted)
                .map(CodeActionOrCommand::CodeAction)
                .collect(),
        )
    }
}

impl LanguageServer {
    //! Symbols

    /// Gets the types & the members of the open projects whose names match the `query`.
    ///
    /// (see [SymbolFinder::find])
    fn symbols(&self, query: &str) -> Option<WorkspaceSymbolResponse> {
        let sources: HashMap<PathBuf, &str> = self.sources();
        let mut paths: Vec<&PathBuf> = sources.keys().collect();
        paths.sort();
        let mut indexes: Vec<ProjectIndex> = Vec::default();
        for path in paths {
            if !indexes
                .iter()
                .any(|index: &ProjectIndex| index.file(path).is_some())
            {
                indexes.push(ProjectIndex::new(path, &sources));
            }
        }
        let mut files: BTreeMap<&Path, &IndexedFile> = BTreeMap::default();
        for file in indexes
            .iter()
            .flat_map(|index: &ProjectIndex| index.files())
        {
            files.entry(file.path()).or_insert(file);
        }
        let symbols = SymbolFinder::new(files.into_values().collect()).find(query);
        Some(WorkspaceSymbolResponse::Nested(symbols))
    }
}

impl LanguageServer {
    //! Complete

    /// Gets the completions of the name being written at the `position`.
    fn complete(&self, position: &TextDocumentPositionParams) -> Option<CompletionResponse> {
        let (path, offset, index): (PathBuf, usize, ProjectIndex) = self.index(position)?;
        let items = TypeCompleter::new(&index).complete(path.as_path(), offset);
        Some(CompletionResponse::Array(items))
    }
}

impl LanguageServer {
    //! Semantic Tokens

    /// Gets the semantic tokens of the open file at the `uri`. (see [SemanticTokenizer])
    fn semantic_tokens(&self, uri: &Uri) -> Option<SemanticTokensResult> {
        let start: TextDocumentPositionParams = TextDocumentPositionParams::new(
            TextDocumentIdentifier::new(uri.clone()),
            Position::new(0, 0),
        );
        let (path, _, index): (PathBuf, usize, ProjectIndex) = self.index(&start)?;
        let data: Vec<SemanticToken> = SemanticTokenizer::new(&index).tokens(path.as_path());
        Some(SemanticTokensResult::Tokens(SemanticTokens {
            result_id: None,
            data,
        }))
    }
}

impl LanguageServer {
    //! Outline

    /// Gets the outline of the open file at the `uri`: its types, with their fields, cases & calls.
    fn outline(&self, uri: &Uri) -> Option<DocumentSymbolResponse> {
        let source: &str = self.files.get(uri.as_str())?.source.as_str();
        let (tree, _): (SchemaFileTree, _) = SchemaFileTree::parse_source_partial(source);
        let lines: LineIndex<'_> = LineIndex::new(source);
        let symbols = OutlineBuilder::new(source, &lines).build(&tree);
        Some(DocumentSymbolResponse::Nested(symbols))
    }
}

impl LanguageServer {
    //! Format

    /// Gets the edits that format the open file at the `uri`.
    ///
    /// # Note
    /// - A formatted file has no edits, & any other is replaced whole.
    /// - A file that isn't open or can't be parsed isn't formatted, so it has no result.
    fn format(&self, uri: &Uri) -> Option<Vec<TextEdit>> {
        let source: &String = &self.files.get(uri.as_str())?.source;
        let formatted: String = SchemaFormatter.format(source.as_str()).ok()?;
        if formatted == *source {
            return Some(Vec::default());
        }
        let all: Span = Span::new(0, source.len() as u32);
        let range: lsp_types::Range = LineIndex::new(source.as_str()).range(all);
        Some(vec![TextEdit::new(range, formatted)])
    }
}

impl LanguageServer {
    //! Check

    /// Checks the open files & their projects, & publishes their diagnostics.
    ///
    /// # Note
    /// - A file with errors alone has only those, & its project isn't checked.
    /// - The open files with the same root folder are checked as one project. (see [RootFinder])
    /// - A file without a root is checked alone.
    /// - A project stops at its first error, which can be in a file that isn't open.
    /// - A file checked alone has no reserved mod name, since its mod path isn't known.
    fn check(&mut self) -> Result<(), LspError> {
        let mut diagnostics: HashMap<String, FileDiagnostics> = HashMap::default();
        let mut open: HashMap<PathBuf, &OpenFile> = HashMap::default();
        let mut roots: BTreeMap<PathBuf, BTreeSet<PathBuf>> = BTreeMap::default();
        let mut alone: Vec<PathBuf> = Vec::default();
        for (key, file) in &self.files {
            let checked: Result<SchemaFile, Vec<Diagnostic>> =
                SchemaFileChecker::new(&file.uri, file.source.as_str()).check();
            let path: Option<PathBuf> = uri_path(&file.uri);
            if let Some(path) = &path {
                open.insert(path.clone(), file);
            }
            let errors: Vec<Diagnostic> = match (checked, path) {
                (Err(errors), _) => errors,
                (Ok(schema_file), Some(path)) => {
                    match RootFinder.root(path.as_path(), &schema_file) {
                        Some(root) => {
                            roots.entry(root).or_default().insert(path);
                        }
                        None => alone.push(path),
                    }
                    Vec::default()
                }
                (Ok(_), None) => Vec::default(),
            };
            diagnostics.insert(key.clone(), (file.uri.clone(), errors));
        }
        let sources: HashMap<PathBuf, &str> = open
            .iter()
            .map(|(path, file): (&PathBuf, &&OpenFile)| (path.clone(), file.source.as_str()))
            .collect();
        let checker: ProjectChecker<'_> = ProjectChecker::new(&sources);
        let mut warnings: HashMap<PathBuf, Vec<LinkWarning>> = HashMap::default();
        for (root, members) in &roots {
            match checker.check_root(root.as_path()) {
                Ok(found) => add_file_warnings(&mut warnings, found),
                Err(error) => self.add_project_error(&mut diagnostics, &open, members, &error),
            }
        }
        for path in alone {
            match checker.check_alone(path.as_path()) {
                Ok(found) => add_file_warnings(&mut warnings, found),
                Err(CompileError::Gen { error, .. })
                    if matches!(*error, GenError::ReservedModName { .. }) => {}
                Err(error) => {
                    let members: BTreeSet<PathBuf> = BTreeSet::from([path]);
                    self.add_project_error(&mut diagnostics, &open, &members, &error);
                }
            }
        }
        self.add_warnings(&mut diagnostics, &open, &warnings);
        self.warnings = warnings;
        self.publish_all(diagnostics)
    }

    /// Adds the warnings of each open file to the `diagnostics`. (see [WarningFinder])
    ///
    /// # Note
    /// - The `open` map has the open file of each path, & the `warnings` the warnings of each path.
    fn add_warnings(
        &self,
        diagnostics: &mut HashMap<String, FileDiagnostics>,
        open: &HashMap<PathBuf, &OpenFile>,
        warnings: &HashMap<PathBuf, Vec<LinkWarning>>,
    ) {
        let sources: HashMap<PathBuf, &str> = self.sources();
        let mut indexes: Vec<ProjectIndex> = Vec::default();
        let mut paths: Vec<&PathBuf> = open.keys().collect();
        paths.sort();
        for path in paths {
            if !indexes
                .iter()
                .any(|index: &ProjectIndex| index.file(path).is_some())
            {
                indexes.push(ProjectIndex::new(path, &sources));
            }
            let Some(index) = indexes
                .iter()
                .find(|index: &&ProjectIndex| index.file(path).is_some())
            else {
                continue;
            };
            let file: &OpenFile = open[path];
            diagnostics
                .entry(file.uri.as_str().to_string())
                .or_insert_with(|| (file.uri.clone(), Vec::default()))
                .1
                .extend(WarningFinder::new(index).find(path, file_warnings(warnings, path)));
        }
    }

    /// Adds the diagnostics of the `error` of a project to the `diagnostics`.
    ///
    /// The `members` are the paths of the open files of the project, & `open` has each open file.
    ///
    /// # Note
    /// - An open file that isn't a member is left to its own project.
    /// - An error of a folder is left out.
    fn add_project_error(
        &self,
        diagnostics: &mut HashMap<String, FileDiagnostics>,
        open: &HashMap<PathBuf, &OpenFile>,
        members: &BTreeSet<PathBuf>,
        error: &CompileError,
    ) {
        let path: &Path = error.path();
        let (uri, source): (Uri, Cow<'_, str>) = match open.get(path) {
            Some(file) if members.contains(path) => {
                (file.uri.clone(), Cow::Borrowed(file.source.as_str()))
            }
            Some(_) => return,
            None => match (path_uri(path), std::fs::read_to_string(path)) {
                (Some(uri), Ok(source)) => (uri, Cow::Owned(source)),
                _ => return,
            },
        };
        let found: Vec<Diagnostic> =
            SchemaFileChecker::new(&uri, source.as_ref()).project_diagnostics(error);
        let (_, file): &mut FileDiagnostics = diagnostics
            .entry(uri.as_str().to_string())
            .or_insert_with(|| (uri.clone(), Vec::default()));
        for diagnostic in found {
            if !file.contains(&diagnostic) {
                file.push(diagnostic);
            }
        }
    }
}

impl LanguageServer {
    //! Publish

    /// Publishes the `diagnostics` of each file.
    ///
    /// # Note
    /// - The diagnostics of an open file are always published.
    /// - The diagnostics of any other file are published when they changed.
    /// - So a file that had diagnostics & has none now gets empty ones.
    fn publish_all(
        &mut self,
        mut diagnostics: HashMap<String, FileDiagnostics>,
    ) -> Result<(), LspError> {
        for (key, (uri, _)) in &self.published {
            diagnostics
                .entry(key.clone())
                .or_insert_with(|| (uri.clone(), Vec::default()));
        }
        for (key, (uri, found)) in diagnostics {
            let version: Option<i32> = self.files.get(&key).map(|file: &OpenFile| file.version);
            let is_published: bool = match self.published.get(&key) {
                Some((_, published)) => *published == found,
                None => found.is_empty(),
            };
            if version.is_none() && is_published {
                continue;
            }
            self.publish(uri.clone(), found.clone(), version)?;
            if found.is_empty() {
                self.published.remove(&key);
            } else {
                self.published.insert(key, (uri, found));
            }
        }
        Ok(())
    }

    /// Publishes the `diagnostics` of the file at the `uri` with the `version`.
    fn publish(
        &self,
        uri: Uri,
        diagnostics: Vec<Diagnostic>,
        version: Option<i32>,
    ) -> Result<(), LspError> {
        let params: PublishDiagnosticsParams =
            PublishDiagnosticsParams::new(uri, diagnostics, version);
        let notification: Notification =
            Notification::new(PublishDiagnostics::METHOD.to_string(), params);
        self.send(Message::Notification(notification))
    }

    /// Sends the `message` to the client.
    fn send(&self, message: Message) -> Result<(), LspError> {
        self.connection
            .sender
            .send(message)
            .map_err(LspError::connection)
    }
}

/// Adds the warnings of each of the `found` schema files to the `warnings` of each path.
fn add_file_warnings(warnings: &mut HashMap<PathBuf, Vec<LinkWarning>>, found: Vec<FileWarnings>) {
    for file in found {
        warnings
            .entry(file.path().to_path_buf())
            .or_default()
            .extend(file.findings().iter().cloned());
    }
}

/// Gets the `warnings` of the schema file at the `path`.
fn file_warnings<'a>(
    warnings: &'a HashMap<PathBuf, Vec<LinkWarning>>,
    path: &Path,
) -> &'a [LinkWarning] {
    warnings.get(path).map_or(&[], Vec::as_slice)
}
