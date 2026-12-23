use crate::language_server::check::file_warnings;
use crate::language_server::{LanguageServer, RequestError};
use crate::{
    ImportOrganizer, IndexedFile, KeywordCompleter, LineIndex, MemberRenamer, ProjectIndex,
    QuickFix, QuickFixer, Reference, ReferenceFinder, TypeCompleter, span_holds,
};
use lex::lexer::Span;
use lsp_server::ErrorCode;
use lsp_types::{
    CodeAction, CodeActionKind, CodeActionOrCommand, CodeActionParams, CodeActionResponse,
    CompletionItem, CompletionParams, CompletionResponse, DocumentFormattingParams,
    PrepareRenameResponse, RenameParams, TextDocumentPositionParams, TextEdit, WorkspaceEdit,
};
use proto_packet_link::LinkWarning;
use proto_packet_parse::SchemaFormatter;
use std::path::{Path, PathBuf};
use std::rc::Rc;

impl LanguageServer {
    //! Format

    /// Gets the edits that format the open file of the `params`.
    ///
    /// # Note
    /// - A formatted file has no edits, and any other is replaced whole.
    /// - A file that isn't open or can't be parsed isn't formatted, so it has no result.
    pub(super) fn format(&self, params: DocumentFormattingParams) -> Option<Vec<TextEdit>> {
        let source: &str = self.open_file(&params.text_document.uri)?.source.as_str();
        let formatted: String = SchemaFormatter.format(source).ok()?;
        if formatted == source {
            return Some(Vec::default());
        }
        let all: Span = Span::new(0, source.len() as u32);
        let range: lsp_types::Range = LineIndex::new(source).range(all);
        Some(vec![TextEdit::new(range, formatted)])
    }
}

impl LanguageServer {
    //! Rename

    /// Gets the range of the name at the position of the `params` that a rename replaces.
    ///
    /// # Note
    /// - A built-in type, a type the project doesn't declare and an import alias have no range.
    /// - A type of a dependency has none either, since other projects can name it.
    /// - So they can't be renamed.
    /// - A field, a case, a call or a sub-service is renamed where it is declared. (see
    ///   [MemberRenamer])
    pub(super) fn prepare_rename(
        &self,
        params: TextDocumentPositionParams,
    ) -> Option<PrepareRenameResponse> {
        let (path, offset, index): (PathBuf, usize, Rc<ProjectIndex>) =
            self.position_index(&params)?;
        let file: &IndexedFile = index.file(path.as_path())?;
        let span: Span = match file.target_at(offset) {
            Some((_, qualified)) => {
                self.type_rename_span(&index, path.as_path(), offset, qualified.as_str())?
            }
            None => MemberRenamer::new(file).name_at(offset)?,
        };
        let range: lsp_types::Range = LineIndex::new(file.source()).range(span);
        Some(PrepareRenameResponse::Range(range))
    }

    /// Gets the span at the `offset` of the file at the `path` that a type rename replaces.
    ///
    /// The type has the `qualified` name.
    fn type_rename_span(
        &self,
        index: &ProjectIndex,
        path: &Path,
        offset: usize,
        qualified: &str,
    ) -> Option<Span> {
        index.declaration(qualified)?;
        if index.is_in_dependency(qualified) {
            return None;
        }
        ReferenceFinder::new(index)
            .find(qualified)
            .into_iter()
            .find(|reference: &Reference<'_>| {
                reference.file().path() == path && span_holds(reference.span(), offset)
            })?
            .rename()
    }

    /// Gets the edits that rename the type or member at the position of the `params`.
    ///
    /// # Note
    /// - A type is renamed in each schema file of its project.
    /// - The name of an import is renamed, but its alias and the names that use the alias stay.
    ///
    /// # Errors
    /// Returns an error if it can't be renamed.
    /// (see [ReferenceFinder::rename] and [MemberRenamer::rename])
    pub(super) fn rename(
        &self,
        params: RenameParams,
    ) -> Result<Option<WorkspaceEdit>, RequestError> {
        let new_name: &str = params.new_name.as_str();
        let Some((path, offset, index)) = self.position_index(&params.text_document_position)
        else {
            return Ok(None);
        };
        let Some(file) = index.file(path.as_path()) else {
            return Ok(None);
        };
        let spans: Vec<(&IndexedFile, Span)> = match file.target_at(offset) {
            Some((_, qualified)) => {
                if self
                    .type_rename_span(&index, path.as_path(), offset, qualified.as_str())
                    .is_none()
                {
                    return Ok(None);
                }
                ReferenceFinder::new(&index)
                    .rename(qualified.as_str(), new_name)
                    .map_err(request_failed)?
                    .into_iter()
                    .filter_map(|reference: Reference<'_>| {
                        Some((reference.file(), reference.rename()?))
                    })
                    .collect()
            }
            None => match MemberRenamer::new(file)
                .rename(offset, new_name)
                .map_err(request_failed)?
            {
                Some(span) => vec![(file, span)],
                None => return Ok(None),
            },
        };
        Ok(Some(self.rename_edit(spans, new_name)))
    }

    /// Creates the workspace edit that replaces each of the `spans` of the files with `new_name`.
    fn rename_edit(&self, spans: Vec<(&IndexedFile, Span)>, new_name: &str) -> WorkspaceEdit {
        let edits: Vec<(&IndexedFile, TextEdit)> = spans
            .into_iter()
            .map(|(file, span): (&IndexedFile, Span)| {
                let range: lsp_types::Range = LineIndex::new(file.source()).range(span);
                (file, TextEdit::new(range, new_name.to_string()))
            })
            .collect();
        self.workspace_edit(edits)
    }
}

impl LanguageServer {
    //! Code Actions

    /// Gets the quick fixes in the range of the `params`, and the import organizing of its file.
    ///
    /// # Note
    /// - A fix is of an error or a warning. (see [QuickFixer] and [ImportOrganizer])
    /// - Only the actions of the kinds the `params` want are given, when they say.
    pub(super) fn code_actions(&self, params: CodeActionParams) -> Option<CodeActionResponse> {
        let (path, index): (PathBuf, Rc<ProjectIndex>) =
            self.file_index(&params.text_document.uri)?;
        let file: &IndexedFile = index.file(path.as_path())?;
        let span: Span = LineIndex::new(file.source()).span(params.range);
        let warnings: &[LinkWarning] = file_warnings(&self.warnings, path.as_path());
        let mut actions: Vec<CodeAction> = QuickFixer::new(&index, warnings)
            .fixes(path.as_path(), span)
            .into_iter()
            .map(|fix: QuickFix| self.quick_fix_action(file, fix))
            .collect();
        if let Some(edit) = ImportOrganizer::new(&index, warnings).organize(path.as_path()) {
            actions.push(self.organize_imports_action(file, edit));
        }
        let only: Option<&[CodeActionKind]> = params.context.only.as_deref();
        Some(
            actions
                .into_iter()
                .filter(|action: &CodeAction| is_kind_wanted(only, action.kind.as_ref()))
                .map(CodeActionOrCommand::CodeAction)
                .collect(),
        )
    }

    /// Creates the code action of the quick `fix` of the `file`.
    fn quick_fix_action(&self, file: &IndexedFile, fix: QuickFix) -> CodeAction {
        CodeAction {
            title: fix.title().to_string(),
            kind: Some(CodeActionKind::QUICKFIX),
            edit: Some(self.workspace_edit(vec![(file, fix.edit().clone())])),
            is_preferred: Some(fix.is_preferred()),
            ..CodeAction::default()
        }
    }

    /// Creates the code action that organizes the imports of the `file` with the `edit`.
    fn organize_imports_action(&self, file: &IndexedFile, edit: TextEdit) -> CodeAction {
        CodeAction {
            title: "Organize imports".to_string(),
            kind: Some(CodeActionKind::SOURCE_ORGANIZE_IMPORTS),
            edit: Some(self.workspace_edit(vec![(file, edit)])),
            ..CodeAction::default()
        }
    }
}

impl LanguageServer {
    //! Complete

    /// Gets the completions of the name being written at the position of the `params`.
    ///
    /// # Note
    /// - A name is a type, or else a keyword or a config name. (see [KeywordCompleter])
    pub(super) fn complete(&self, params: CompletionParams) -> Option<CompletionResponse> {
        let (path, offset, index): (PathBuf, usize, Rc<ProjectIndex>) =
            self.position_index(&params.text_document_position)?;
        let mut items: Vec<CompletionItem> =
            TypeCompleter::new(&index).complete(path.as_path(), offset);
        if items.is_empty() {
            items = KeywordCompleter::new(index.file(path.as_path())?).complete(offset);
        }
        Some(CompletionResponse::Array(items))
    }
}

/// Creates the error of a request that failed with the `message`.
fn request_failed(message: String) -> RequestError {
    (ErrorCode::RequestFailed, message)
}

/// Checks if an action of the `kind` is wanted, when the client wants `only` some kinds.
///
/// # Note
/// - A kind is wanted when it is one of `only`, or a kind of one. (ex: `source.organizeImports`)
/// - Without `only` or a kind, every action is wanted.
fn is_kind_wanted(only: Option<&[CodeActionKind]>, kind: Option<&CodeActionKind>) -> bool {
    let (Some(only), Some(kind)) = (only, kind) else {
        return true;
    };
    only.iter().any(|wanted: &CodeActionKind| {
        kind.as_str() == wanted.as_str()
            || kind
                .as_str()
                .strip_prefix(wanted.as_str())
                .is_some_and(|rest: &str| rest.starts_with('.'))
    })
}
