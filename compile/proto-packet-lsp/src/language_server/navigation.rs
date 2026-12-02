use crate::language_server::LanguageServer;
use crate::{
    Definition, DefinitionFinder, IndexedFile, LayoutTable, LineIndex, OutlineBuilder,
    ProjectChecker, ProjectIndex, Reference, ReferenceFinder, SymbolFinder, path_uri,
};
use lex::lexer::Span;
use lsp_types::{
    DocumentSymbol, DocumentSymbolParams, DocumentSymbolResponse, GotoDefinitionParams,
    GotoDefinitionResponse, Hover, HoverContents, HoverParams, Location, MarkupContent, MarkupKind,
    ReferenceParams, Uri, WorkspaceSymbol, WorkspaceSymbolParams, WorkspaceSymbolResponse,
};
use proto_packet_parse::{SchemaFileTree, TypeDecTree};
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

    /// Gets the hover of the name at the position of the `params`: the declaration of its type.
    ///
    /// # Note
    /// - A struct also has its layout, when its project links. (see [LayoutTable])
    pub(super) fn hover(&self, params: HoverParams) -> Option<Hover> {
        let (path, offset, index): (PathBuf, usize, ProjectIndex) =
            self.position_index(&params.text_document_position_params)?;
        let definition: Definition = DefinitionFinder::new(&index).find(path.as_path(), offset)?;
        let mut value: String = format!("```pps\n{}\n```", definition.declaration());
        if let Some(table) = self.layout_table(&index, path.as_path(), offset) {
            value.push_str("\n\n");
            value.push_str(table.as_str());
        }
        let source: &str = index.file(path.as_path())?.source();
        Some(Hover {
            contents: HoverContents::Markup(MarkupContent {
                kind: MarkupKind::Markdown,
                value,
            }),
            range: Some(LineIndex::new(source).range(definition.name())),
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
    //! Symbols

    /// Gets the outline of the open file of the `params`: its types, with their members.
    pub(super) fn outline(&self, params: DocumentSymbolParams) -> Option<DocumentSymbolResponse> {
        let source: &str = self.open_file(&params.text_document.uri)?.source.as_str();
        let (tree, _): (SchemaFileTree, _) = SchemaFileTree::parse_source_partial(source);
        let lines: LineIndex<'_> = LineIndex::new(source);
        let symbols: Vec<DocumentSymbol> = OutlineBuilder::new(source, &lines).build(&tree);
        Some(DocumentSymbolResponse::Nested(symbols))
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
