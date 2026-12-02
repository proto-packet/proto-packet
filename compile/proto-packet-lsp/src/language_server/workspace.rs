use crate::language_server::{LanguageServer, OpenFile};
use crate::{IndexedFile, LineIndex, ProjectIndex, path_uri, uri_path};
use lex::lexer::Span;
use lsp_types::{
    AnnotatedTextEdit, DocumentChanges, Location, OneOf, OptionalVersionedTextDocumentIdentifier,
    TextDocumentEdit, TextDocumentPositionParams, TextEdit, Uri, WorkspaceEdit,
};
use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};

impl LanguageServer {
    //! Open Files

    /// Gets the open file at the `uri`.
    pub(super) fn open_file(&self, uri: &Uri) -> Option<&OpenFile> {
        self.files.get(uri.as_str())
    }

    /// Gets each open file, by its path.
    pub(super) fn open_paths(&self) -> HashMap<PathBuf, &OpenFile> {
        self.files
            .values()
            .filter_map(|file: &OpenFile| Some((uri_path(&file.uri)?, file)))
            .collect()
    }

    /// Gets the source of each open file, by its path.
    pub(super) fn sources(&self) -> HashMap<PathBuf, &str> {
        self.open_paths()
            .into_iter()
            .map(|(path, file): (PathBuf, &OpenFile)| (path, file.source.as_str()))
            .collect()
    }
}

impl LanguageServer {
    //! Projects

    /// Gets the path of the open file at the `uri`, & the index of its project.
    pub(super) fn file_index(&self, uri: &Uri) -> Option<(PathBuf, ProjectIndex)> {
        let path: PathBuf = uri_path(&self.open_file(uri)?.uri)?;
        let index: ProjectIndex = ProjectIndex::new(path.as_path(), &self.sources());
        Some((path, index))
    }

    /// Gets the path of the open file at the `position`, the offset in it & its project index.
    pub(super) fn position_index(
        &self,
        position: &TextDocumentPositionParams,
    ) -> Option<(PathBuf, usize, ProjectIndex)> {
        let (path, index): (PathBuf, ProjectIndex) =
            self.file_index(&position.text_document.uri)?;
        let source: &str = index.file(path.as_path())?.source();
        let offset: usize = LineIndex::new(source).offset(position.position);
        Some((path, offset, index))
    }

    /// Gets the index of each project of the open files with the `sources`.
    ///
    /// # Note
    /// - The projects are indexed from the open files in the order of their paths.
    /// - An open file in the index of an earlier file has no index of its own.
    pub(super) fn project_indexes(&self, sources: &HashMap<PathBuf, &str>) -> Vec<ProjectIndex> {
        let mut paths: Vec<&PathBuf> = sources.keys().collect();
        paths.sort();
        let mut indexes: Vec<ProjectIndex> = Vec::default();
        for path in paths {
            if !indexes
                .iter()
                .any(|index: &ProjectIndex| index.file(path).is_some())
            {
                indexes.push(ProjectIndex::new(path, sources));
            }
        }
        indexes
    }
}

impl LanguageServer {
    //! Locations

    /// Gets the location of the `span` in the `file`.
    pub(super) fn location(&self, file: &IndexedFile, span: Span) -> Option<Location> {
        let uri: Uri = path_uri(file.path())?;
        Some(Location::new(
            uri,
            LineIndex::new(file.source()).range(span),
        ))
    }

    /// Creates the workspace edit of the `edits` of the schema files.
    ///
    /// # Note
    /// - The edits of an open file are of its version.
    pub(super) fn workspace_edit(&self, edits: Vec<(&IndexedFile, TextEdit)>) -> WorkspaceEdit {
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
                let version: Option<i32> = self.open_file(&uri).map(|file: &OpenFile| file.version);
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
