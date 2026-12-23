use crate::{IndexedFile, LineIndex, OutlineBuilder, path_uri};
use lsp_types::{DocumentSymbol, Location, OneOf, Uri, WorkspaceSymbol};
use std::iter::Peekable;
use std::slice::Iter;

/// A finder of the types of schema files, and of their fields, cases and calls, by their names.
#[derive(Clone, Debug)]
pub(crate) struct SymbolFinder<'a> {
    files: Vec<&'a IndexedFile>,
}

impl<'a> SymbolFinder<'a> {
    //! Construction

    /// Creates a new [SymbolFinder] of the symbols of the `files`.
    pub(crate) const fn new(files: Vec<&'a IndexedFile>) -> Self {
        Self { files }
    }
}

impl SymbolFinder<'_> {
    //! Find

    /// Finds the symbols whose names have the chars of the `query` in order, in any case.
    ///
    /// # Note
    /// - An empty query matches every symbol.
    /// - A type is in its mod path, and a field, a case or a call in the qualified name of its
    ///   type.
    pub(crate) fn find(&self, query: &str) -> Vec<WorkspaceSymbol> {
        let query: Vec<char> = query.to_lowercase().chars().collect();
        let mut found: Vec<WorkspaceSymbol> = Vec::default();
        for file in &self.files {
            let Some(uri) = path_uri(file.path()) else {
                continue;
            };
            let lines: LineIndex<'_> = LineIndex::new(file.source());
            for symbol in OutlineBuilder::new(file.source(), &lines).build(file.tree()) {
                let qualified: String = file.qualified(symbol.name.as_str());
                for member in symbol.children.iter().flatten() {
                    if is_match(member.name.as_str(), &query) {
                        found.push(self.symbol(&uri, member, qualified.as_str()));
                    }
                }
                if is_match(symbol.name.as_str(), &query) {
                    found.push(self.symbol(&uri, &symbol, file.mod_path()));
                }
            }
        }
        found
    }

    /// Creates the workspace symbol of the document `symbol` of the file at the `uri`.
    ///
    /// The symbol is in the `container`.
    fn symbol(&self, uri: &Uri, symbol: &DocumentSymbol, container: &str) -> WorkspaceSymbol {
        WorkspaceSymbol {
            name: symbol.name.clone(),
            kind: symbol.kind,
            tags: None,
            container_name: Some(container.to_string()),
            location: OneOf::Left(Location::new(uri.clone(), symbol.selection_range)),
            data: None,
        }
    }
}

/// Checks if the `name` has the chars of the lowercase `query` in order, in any case.
fn is_match(name: &str, query: &[char]) -> bool {
    let mut rest: Peekable<Iter<'_, char>> = query.iter().peekable();
    for c in name.to_lowercase().chars() {
        if rest.peek() == Some(&&c) {
            rest.next();
        }
    }
    rest.peek().is_none()
}
