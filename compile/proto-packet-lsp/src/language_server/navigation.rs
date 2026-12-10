use crate::language_server::LanguageServer;
use crate::{
    Definition, DefinitionFinder, Doc, DocFinder, FoldingRangeFinder, IndexedFile, LayoutTable,
    LineIndex, OutlineBuilder, ProjectChecker, ProjectIndex, Reference, ReferenceFinder,
    SymbolFinder, path_uri, span_holds,
};
use lex::lexer::Span;
use lsp_types::{
    DocumentHighlight, DocumentHighlightKind, DocumentHighlightParams, DocumentSymbol,
    DocumentSymbolParams, DocumentSymbolResponse, FoldingRange, FoldingRangeParams,
    GotoDefinitionParams, GotoDefinitionResponse, Hover, HoverContents, HoverParams, Location,
    MarkupContent, MarkupKind, ReferenceParams, Uri, WorkspaceSymbol, WorkspaceSymbolParams,
    WorkspaceSymbolResponse,
};
use proto_packet_parse::{NameTree, SchemaFileTree, TypeDecTree};
use proto_packet_tree::LinkedProject;
use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};

impl LanguageServer {
    //! Definitions

    /// Gets the location of the declaration of the type at the position of the `params`.
    ///
    /// # Note
    /// - Only a name in an open file has a declaration. (see [DefinitionFinder])
    pub(super) fn definition(
        &self,
        params: GotoDefinitionParams,
    ) -> Option<GotoDefinitionResponse> {
        let (path, offset, index): (PathBuf, usize, ProjectIndex) =
            self.position_index(&params.text_document_position_params)?;
        let definition: Definition = DefinitionFinder::new(&index).find(path.as_path(), offset)?;
        let uri: Uri = path_uri(definition.path())?;
        let range: lsp_types::Range =
            LineIndex::new(definition.source()).range(definition.type_name());
        Some(GotoDefinitionResponse::Scalar(Location::new(uri, range)))
    }

    /// Gets the hover of the name at the position of the `params`.
    ///
    /// # Note
    /// - A name of a type is the declaration of its type.
    /// - A struct also has its layout, when its project links. (see [LayoutTable])
    /// - A built-in type, a keyword & a config name have their docs. (see [DocFinder])
    pub(super) fn hover(&self, params: HoverParams) -> Option<Hover> {
        let (path, offset, index): (PathBuf, usize, ProjectIndex) =
            self.position_index(&params.text_document_position_params)?;
        let (span, value): (Span, String) =
            match DefinitionFinder::new(&index).find(path.as_path(), offset) {
                Some(definition) => (
                    definition.name(),
                    self.declaration_hover(&index, path.as_path(), offset, &definition),
                ),
                None => {
                    let doc: Doc = DocFinder::new(&index).find(path.as_path(), offset)?;
                    (doc.span(), doc.markdown())
                }
            };
        let source: &str = index.file(path.as_path())?.source();
        Some(Hover {
            contents: HoverContents::Markup(MarkupContent {
                kind: MarkupKind::Markdown,
                value,
            }),
            range: Some(LineIndex::new(source).range(span)),
        })
    }

    /// Gets the hover of the `definition` of the name at the `offset` of the file at the `path`.
    fn declaration_hover(
        &self,
        index: &ProjectIndex,
        path: &Path,
        offset: usize,
        definition: &Definition,
    ) -> String {
        let mut value: String = format!("```pps\n{}\n```", definition.declaration());
        if let Some(table) = self.layout_table(index, path, offset) {
            value.push_str("\n\n");
            value.push_str(table.as_str());
        }
        value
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

    /// Gets the location of each name that names the type at the position of the `params`.
    ///
    /// # Note
    /// - The declaration is a location too when the `params` include it.
    pub(super) fn references(&self, params: ReferenceParams) -> Option<Vec<Location>> {
        let is_declaration_included: bool = params.context.include_declaration;
        let (path, offset, index): (PathBuf, usize, ProjectIndex) =
            self.position_index(&params.text_document_position)?;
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
    //! Highlights

    /// Gets the names in the open file of the `params` that name what its position names.
    ///
    /// # Note
    /// - A type is its declaration, which is a write, & each name of it, which is a read.
    /// - A name that names no declared type is each name with its text. (ex: `u8`)
    pub(super) fn highlights(
        &self,
        params: DocumentHighlightParams,
    ) -> Option<Vec<DocumentHighlight>> {
        let (path, offset, index): (PathBuf, usize, ProjectIndex) =
            self.position_index(&params.text_document_position_params)?;
        let file: &IndexedFile = index.file(path.as_path())?;
        let spans: Vec<(Span, DocumentHighlightKind)> = match file.target_at(offset) {
            Some((_, qualified)) => ReferenceFinder::new(&index)
                .find(qualified.as_str())
                .into_iter()
                .filter(|reference: &Reference<'_>| reference.file().path() == path)
                .map(
                    |reference: Reference<'_>| match reference.is_declaration() {
                        true => (reference.span(), DocumentHighlightKind::WRITE),
                        false => (reference.span(), DocumentHighlightKind::READ),
                    },
                )
                .collect(),
            None => self.name_highlights(file, offset)?,
        };
        let lines: LineIndex<'_> = LineIndex::new(file.source());
        let highlights: Vec<DocumentHighlight> = spans
            .into_iter()
            .map(
                |(span, kind): (Span, DocumentHighlightKind)| DocumentHighlight {
                    range: lines.range(span),
                    kind: Some(kind),
                },
            )
            .collect();
        Some(highlights)
    }

    /// Gets the span of each name of the `file` with the text of the name at the byte `offset`.
    fn name_highlights(
        &self,
        file: &IndexedFile,
        offset: usize,
    ) -> Option<Vec<(Span, DocumentHighlightKind)>> {
        let names: Vec<&NameTree> = file.names();
        let text: String = names
            .iter()
            .find(|name: &&&NameTree| span_holds(name.span(), offset))?
            .to_text(file.source());
        let spans: Vec<(Span, DocumentHighlightKind)> = names
            .into_iter()
            .filter(|name: &&NameTree| name.to_text(file.source()) == text)
            .map(|name: &NameTree| (name.span(), DocumentHighlightKind::READ))
            .collect();
        Some(spans)
    }
}

impl LanguageServer {
    //! Symbols

    /// Gets the outline of the open file of the `params`: its types, with their members.
    pub(super) fn outline(&self, params: DocumentSymbolParams) -> Option<DocumentSymbolResponse> {
        let source: &str = self.open_file(&params.text_document.uri)?.source.as_str();
        let (tree, _): (SchemaFileTree, _) = SchemaFileTree::parse_source_partial(source);
        let lines: LineIndex<'_> = LineIndex::new(source);
        let symbols: Vec<DocumentSymbol> = OutlineBuilder::new(source, &lines).build(&tree);
        Some(DocumentSymbolResponse::Nested(symbols))
    }

    /// Gets the ranges of the open file of the `params` that can be folded.
    ///
    /// (see [FoldingRangeFinder])
    pub(super) fn folding_ranges(&self, params: FoldingRangeParams) -> Option<Vec<FoldingRange>> {
        let source: &str = self.open_file(&params.text_document.uri)?.source.as_str();
        let (tree, _): (SchemaFileTree, _) = SchemaFileTree::parse_source_partial(source);
        let lines: LineIndex<'_> = LineIndex::new(source);
        let is_line_folding_only: bool = self
            .client
            .text_document
            .as_ref()
            .and_then(|document| document.folding_range.as_ref())
            .and_then(|folding| folding.line_folding_only)
            .unwrap_or(false);
        Some(FoldingRangeFinder::new(source, &lines, is_line_folding_only).find(&tree))
    }

    /// Gets the types & the members of the open projects whose names match the query.
    ///
    /// (see [SymbolFinder::find])
    pub(super) fn symbols(&self, params: WorkspaceSymbolParams) -> Option<WorkspaceSymbolResponse> {
        let sources: HashMap<PathBuf, &str> = self.sources();
        let indexes: Vec<ProjectIndex> = self.project_indexes(&sources);
        let mut files: BTreeMap<&Path, &IndexedFile> = BTreeMap::default();
        for file in indexes.iter().flat_map(ProjectIndex::files) {
            files.entry(file.path()).or_insert(file);
        }
        let symbols: Vec<WorkspaceSymbol> =
            SymbolFinder::new(files.into_values().collect()).find(params.query.as_str());
        Some(WorkspaceSymbolResponse::Nested(symbols))
    }
}
