use crate::language_server::{LanguageServer, OpenFile};
use crate::{
    IndexedFile, LineIndex, ProjectChecker, ProjectIndex, path_uri, synthetic_path, uri_key,
    uri_path,
};
use lex::lexer::Span;
use lsp_types::{
    AnnotatedTextEdit, DocumentChanges, Location, OneOf, OptionalVersionedTextDocumentIdentifier,
    TextDocumentEdit, TextDocumentPositionParams, TextEdit, Uri, WorkspaceEdit,
};
use proto_packet_tree::LinkedProject;
use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};
use std::rc::Rc;

impl LanguageServer {
    //! Open Files

    /// Gets the open file at the `uri`.
    pub(super) fn open_file(&self, uri: &Uri) -> Option<&OpenFile> {
        self.files.get(&uri_key(uri))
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

    /// Resolves the URI for the schema file at the `path`.
    pub(super) fn file_uri(&self, path: &Path) -> Option<Uri> {
        if let Some(file) = self.open_paths().get(path) {
            return Some(file.uri.clone());
        }
        if let Some(file) = self.files.values().find(|file: &&OpenFile| {
            uri_path(&file.uri).is_none() && synthetic_path(&file.uri) == path
        }) {
            return Some(file.uri.clone());
        }
        path_uri(path)
    }
}

impl LanguageServer {
    //! Projects

    /// Gets the path of the open file at the `uri` and the index of its project.
    pub(super) fn file_index(&self, uri: &Uri) -> Option<(PathBuf, Rc<ProjectIndex>)> {
        let open: &OpenFile = self.open_file(uri)?;
        if let Some(path) = uri_path(&open.uri) {
            let sources: HashMap<PathBuf, &str> = self.sources();
            let index: Rc<ProjectIndex> = self.index_for_path(path.as_path(), &sources);
            Some((path, index))
        } else {
            let path: PathBuf = synthetic_path(&open.uri);
            let index: Rc<ProjectIndex> =
                Rc::new(ProjectIndex::single(path.clone(), open.source.clone()));
            Some((path, index))
        }
    }

    /// Gets or caches the project index for the schema file at the `path`.
    fn index_for_path(&self, path: &Path, sources: &HashMap<PathBuf, &str>) -> Rc<ProjectIndex> {
        let root: PathBuf =
            ProjectIndex::resolve_root(path, sources, self.workspace_roots.as_slice());
        if let Some(index) = self.indexes.borrow().get(&root) {
            return Rc::clone(index);
        }
        let index: Rc<ProjectIndex> = Rc::new(ProjectIndex::for_root(root.clone(), sources));
        self.indexes.borrow_mut().insert(root, Rc::clone(&index));
        index
    }

    /// Gets or caches the linked project for the `root` folder.
    pub(super) fn linked_project(&self, root: &Path) -> Option<Rc<LinkedProject>> {
        if root.as_os_str().is_empty() {
            return None;
        }
        if let Some(cached) = self.linked.borrow().get(root) {
            return cached.clone();
        }
        let sources: HashMap<PathBuf, &str> = self.sources();
        let linked: Option<Rc<LinkedProject>> = ProjectChecker::new(&sources)
            .link_root(root)
            .ok()
            .map(Rc::new);
        self.linked
            .borrow_mut()
            .insert(root.to_path_buf(), linked.clone());
        linked
    }

    /// Gets the path of the open file at the `position`, the offset in it and its project index.
    pub(super) fn position_index(
        &self,
        position: &TextDocumentPositionParams,
    ) -> Option<(PathBuf, usize, Rc<ProjectIndex>)> {
        let (path, index): (PathBuf, Rc<ProjectIndex>) =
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
    pub(super) fn project_indexes(
        &self,
        sources: &HashMap<PathBuf, &str>,
    ) -> Vec<Rc<ProjectIndex>> {
        let mut paths: Vec<&PathBuf> = sources.keys().collect();
        paths.sort();
        let mut indexes: Vec<Rc<ProjectIndex>> = Vec::default();
        for path in paths {
            if !indexes
                .iter()
                .any(|index: &Rc<ProjectIndex>| index.file(path).is_some())
            {
                indexes.push(self.index_for_path(path, sources));
            }
        }
        indexes
    }
}

impl LanguageServer {
    //! Locations

    /// Gets the location of the `span` in the `file`.
    pub(super) fn location(&self, file: &IndexedFile, span: Span) -> Option<Location> {
        let uri: Uri = self.file_uri(file.path())?;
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
                let uri: Uri = self.file_uri(path)?;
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
