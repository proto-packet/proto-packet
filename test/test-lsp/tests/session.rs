use lsp_types::notification::Notification;
use lsp_types::request::{
    CodeActionRequest, Completion, DocumentHighlightRequest, DocumentSymbolRequest,
    FoldingRangeRequest, Formatting, GotoDefinition, HoverRequest, PrepareRenameRequest,
    References, Rename, Request, SemanticTokensFullRequest,
};
use lsp_types::{
    CodeActionContext, CodeActionKind, CodeActionParams, CodeActionProviderCapability,
    CompletionItem, CompletionParams, CompletionResponse, DocumentFormattingParams,
    DocumentHighlightParams, DocumentSymbolParams, FoldingRangeParams,
    FoldingRangeProviderCapability, FormattingOptions, GotoDefinitionParams, HoverParams,
    HoverProviderCapability, OneOf, Position, Range, ReferenceContext, ReferenceParams,
    RenameParams, SemanticTokensFullOptions, SemanticTokensParams,
    SemanticTokensServerCapabilities, ServerCapabilities, TextDocumentIdentifier,
    TextDocumentPositionParams, TextDocumentSyncCapability, TextDocumentSyncKind,
};
use proto_packet_test_lsp::LspClient;

/// A request that the server doesn't have.
enum UnknownRequest {}

impl Request for UnknownRequest {
    type Params = ();
    type Result = ();
    const METHOD: &'static str = "test/unknownRequest";
}

/// A notification that the server doesn't have.
enum UnknownNotification {}

impl Notification for UnknownNotification {
    type Params = ();
    const METHOD: &'static str = "test/unknownNotification";
}

/// The code of the error of a request for a method that a server doesn't have.
const METHOD_NOT_FOUND: i64 = -32601;

/// Gets the completions at the `position`.
fn complete(client: &mut LspClient, position: TextDocumentPositionParams) -> Vec<CompletionItem> {
    let params: CompletionParams = CompletionParams {
        text_document_position: position,
        work_done_progress_params: Default::default(),
        partial_result_params: Default::default(),
        context: None,
    };
    match client.request::<Completion>(params) {
        Some(CompletionResponse::Array(items)) => items,
        response => panic!("expected items: {response:?}"),
    }
}

/// Checks that each request of the whole `document`, which isn't open, has no result.
fn file_requests_that_are_not_open(
    client: &mut LspClient,
    document: TextDocumentIdentifier,
    position: Position,
) {
    let formatting: DocumentFormattingParams = DocumentFormattingParams {
        text_document: document.clone(),
        options: FormattingOptions::default(),
        work_done_progress_params: Default::default(),
    };
    assert_eq!(client.request::<Formatting>(formatting), None);
    let outline: DocumentSymbolParams = DocumentSymbolParams {
        text_document: document.clone(),
        work_done_progress_params: Default::default(),
        partial_result_params: Default::default(),
    };
    assert_eq!(client.request::<DocumentSymbolRequest>(outline), None);
    let tokens: SemanticTokensParams = SemanticTokensParams {
        text_document: document.clone(),
        work_done_progress_params: Default::default(),
        partial_result_params: Default::default(),
    };
    assert_eq!(client.request::<SemanticTokensFullRequest>(tokens), None);
    let folding: FoldingRangeParams = FoldingRangeParams {
        text_document: document.clone(),
        work_done_progress_params: Default::default(),
        partial_result_params: Default::default(),
    };
    assert_eq!(client.request::<FoldingRangeRequest>(folding), None);
    let actions: CodeActionParams = CodeActionParams {
        text_document: document,
        range: Range::new(position, position),
        context: CodeActionContext::default(),
        work_done_progress_params: Default::default(),
        partial_result_params: Default::default(),
    };
    assert_eq!(client.request::<CodeActionRequest>(actions), None);
}

#[test]
fn capabilities() {
    // the server takes the whole text of a file on each change, as the client sends it
    let client: LspClient = LspClient::start();
    let capabilities: &ServerCapabilities = client.capabilities();
    assert_eq!(
        capabilities.text_document_sync,
        Some(TextDocumentSyncCapability::Kind(TextDocumentSyncKind::FULL))
    );

    // it has each request that it answers
    let yes: Option<OneOf<bool, _>> = Some(OneOf::Left(true));
    assert_eq!(capabilities.document_formatting_provider, yes);
    assert_eq!(capabilities.definition_provider, Some(OneOf::Left(true)));
    assert_eq!(capabilities.references_provider, Some(OneOf::Left(true)));
    assert_eq!(
        capabilities.document_symbol_provider,
        Some(OneOf::Left(true))
    );
    assert_eq!(
        capabilities.workspace_symbol_provider,
        Some(OneOf::Left(true))
    );
    assert_eq!(
        capabilities.hover_provider,
        Some(HoverProviderCapability::Simple(true))
    );
    assert_eq!(
        capabilities.document_highlight_provider,
        Some(OneOf::Left(true))
    );
    assert_eq!(
        capabilities.folding_range_provider,
        Some(FoldingRangeProviderCapability::Simple(true))
    );
}

#[test]
fn capabilities_with_options() {
    // a rename is prepared, a `.` asks for completions, and the code actions have two kinds
    let client: LspClient = LspClient::start();
    let capabilities: &ServerCapabilities = client.capabilities();
    let Some(OneOf::Right(rename)) = &capabilities.rename_provider else {
        panic!("expected rename options");
    };
    assert_eq!(rename.prepare_provider, Some(true));
    let completion = capabilities.completion_provider.as_ref().expect("options");
    assert_eq!(completion.trigger_characters, Some(vec![".".to_string()]));
    let Some(CodeActionProviderCapability::Options(actions)) = &capabilities.code_action_provider
    else {
        panic!("expected code action options");
    };
    assert_eq!(
        actions.code_action_kinds,
        Some(vec![
            CodeActionKind::QUICKFIX,
            CodeActionKind::SOURCE_ORGANIZE_IMPORTS
        ])
    );
    let Some(SemanticTokensServerCapabilities::SemanticTokensOptions(tokens)) =
        &capabilities.semantic_tokens_provider
    else {
        panic!("expected semantic token options");
    };
    assert_eq!(tokens.full, Some(SemanticTokensFullOptions::Bool(true)));
    assert_eq!(tokens.range, None);
}

#[test]
fn unknown_messages() {
    // a request for a method the server doesn't have is an error, and a notification is ignored
    let mut client: LspClient = LspClient::start();
    let (code, message): (i64, String) = client.request_error::<UnknownRequest>(());
    assert_eq!(code, METHOD_NOT_FOUND);
    assert_eq!(message, "unknown method: test/unknownRequest");
    client.notify::<UnknownNotification>(());

    // the server goes on
    client.open("shapes.pps");
    assert_eq!(client.diagnostics("shapes.pps"), Vec::default());
}

#[test]
fn file_that_is_not_open() {
    // a request of a file that isn't open has no result
    let mut client: LspClient = LspClient::start();
    client.open("shapes.pps");
    let position: TextDocumentPositionParams = client.at("points.pps", "Point", 1);
    let document: TextDocumentIdentifier = position.text_document.clone();
    let definition: GotoDefinitionParams = GotoDefinitionParams {
        text_document_position_params: position.clone(),
        work_done_progress_params: Default::default(),
        partial_result_params: Default::default(),
    };
    assert_eq!(client.request::<GotoDefinition>(definition), None);
    let hover: HoverParams = HoverParams {
        text_document_position_params: position.clone(),
        work_done_progress_params: Default::default(),
    };
    assert_eq!(client.request::<HoverRequest>(hover), None);
    let references: ReferenceParams = ReferenceParams {
        text_document_position: position.clone(),
        work_done_progress_params: Default::default(),
        partial_result_params: Default::default(),
        context: ReferenceContext {
            include_declaration: true,
        },
    };
    assert_eq!(client.request::<References>(references), None);
    assert_eq!(
        client.request::<PrepareRenameRequest>(position.clone()),
        None
    );
    let rename: RenameParams = RenameParams {
        text_document_position: position.clone(),
        new_name: "Spot".to_string(),
        work_done_progress_params: Default::default(),
    };
    assert_eq!(client.request::<Rename>(rename), None);
    let completion: CompletionParams = CompletionParams {
        text_document_position: position.clone(),
        work_done_progress_params: Default::default(),
        partial_result_params: Default::default(),
        context: None,
    };
    assert_eq!(client.request::<Completion>(completion), None);
    let highlights: DocumentHighlightParams = DocumentHighlightParams {
        text_document_position_params: position.clone(),
        work_done_progress_params: Default::default(),
        partial_result_params: Default::default(),
    };
    assert_eq!(client.request::<DocumentHighlightRequest>(highlights), None);
    file_requests_that_are_not_open(&mut client, document, position.position);
}

#[test]
fn closed_file() {
    // a closed file isn't open, so a request of it has no result
    let mut client: LspClient = LspClient::start();
    client.open("points.pps");
    let hover: HoverParams = HoverParams {
        text_document_position_params: client.at("points.pps", "Point", 1),
        work_done_progress_params: Default::default(),
    };
    assert!(client.request::<HoverRequest>(hover.clone()).is_some());
    client.close("points.pps");
    assert_eq!(client.request::<HoverRequest>(hover), None);
}

#[test]
fn position_past_the_end() {
    // a position past the end of its line is the end of the line
    let mut client: LspClient = LspClient::start();
    let text: String = client
        .text("shapes.pps")
        .replace("    corner: points.Point = 3;", "    size: ");
    client.open_with("shapes.pps", text.as_str());
    let end: TextDocumentPositionParams = client.at("shapes.pps", "size: ", 6);
    let mut past: TextDocumentPositionParams = end.clone();
    past.position.character += 500;
    let at_end: Vec<CompletionItem> = complete(&mut client, end);
    assert!(!at_end.is_empty());
    assert_eq!(complete(&mut client, past.clone()), at_end);

    // a line past the last line is the end of the text, where a type declaration starts
    past.position = Position::new(500, 0);
    let at_end: Vec<CompletionItem> = complete(&mut client, past.clone());
    assert_eq!(
        at_end
            .first()
            .map(|item: &CompletionItem| item.label.as_str()),
        Some("struct")
    );
    let hover: HoverParams = HoverParams {
        text_document_position_params: past,
        work_done_progress_params: Default::default(),
    };
    assert_eq!(client.request::<HoverRequest>(hover), None);
}
