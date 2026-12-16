use crate::{LineIndex, span_holds};
use lex::lexer::Span;
use lsp_types::{Position, Range, TextEdit};
use proto_packet_parse::{ImportTree, NameTree, ParseError, SchemaFileTree, TypeDecTree};
use proto_packet_tree::ModName;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

/// A parsed schema file of a project, with the names it uses.
#[derive(Clone, Debug)]
pub(crate) struct IndexedFile {
    path: PathBuf,
    source: String,
    mod_path: String,
    tree: SchemaFileTree,
}

impl IndexedFile {
    //! Construction

    /// Creates the [IndexedFile] of the schema file at the `path` with the `source`.
    ///
    /// The file is in the project in the `root` folder.
    pub(crate) fn new(root: &Path, path: PathBuf, source: String) -> Self {
        let mod_path: String = mod_path(root, path.as_path()).unwrap_or_default();
        let (tree, _): (SchemaFileTree, Vec<ParseError>) =
            SchemaFileTree::parse_source_partial(source.as_str());
        Self {
            path,
            source,
            mod_path,
            tree,
        }
    }
}

impl IndexedFile {
    //! Mounts

    /// Puts the schema file in the dependency that is mounted on the `mount`. Returns the file itself.
    pub(crate) fn with_mount(mut self, mount: &ModName) -> Self {
        self.mod_path = format!("{mount}.{}", self.mod_path);
        self
    }
}

impl IndexedFile {
    //! Properties

    /// Gets the path.
    pub(crate) fn path(&self) -> &Path {
        self.path.as_path()
    }

    /// Gets the source.
    pub(crate) fn source(&self) -> &str {
        self.source.as_str()
    }

    /// Gets the mod path. (ex: `a.b` for `a/b.pps`)
    ///
    /// # Note
    /// - A schema file of a dependency is in its mod. (ex: `core.a.b`)
    pub(crate) fn mod_path(&self) -> &str {
        self.mod_path.as_str()
    }

    /// Gets the parsed tree, with what has no errors.
    pub(crate) const fn tree(&self) -> &SchemaFileTree {
        &self.tree
    }

    /// Gets the qualified name of the type of the schema file with the `type_name`.
    pub(crate) fn qualified(&self, type_name: &str) -> String {
        format!("{}.{type_name}", self.mod_path)
    }

    /// Gets the type declaration with the `type_name`.
    pub(crate) fn type_dec(&self, type_name: &str) -> Option<&TypeDecTree> {
        self.tree
            .type_decs
            .iter()
            .find(|type_dec: &&TypeDecTree| type_dec.type_name().text(self.source()) == type_name)
    }
}

impl IndexedFile {
    //! Names

    /// Gets each name that names a type.
    ///
    /// A name is the name of an import, or a name in the type of a field, a case or a call.
    pub(crate) fn names(&self) -> Vec<&NameTree> {
        names(&self.tree)
    }

    /// Gets the qualified name of the type that the `name` names.
    ///
    /// # Note
    /// - A name without a mod path is a type of the schema file or an import.
    /// - A built-in type has no qualified name.
    pub(crate) fn resolve(&self, name: &NameTree) -> Option<String> {
        let text: String = name.to_text(self.source());
        if text.contains('.') {
            return Some(text);
        }
        if self.type_dec(text.as_str()).is_some() {
            return Some(self.qualified(text.as_str()));
        }
        self.import_of(text.as_str())
            .map(|import: &ImportTree| import.name.to_text(self.source()))
    }

    /// Gets the import of the type the schema file names with the `local` name.
    pub(crate) fn import_of(&self, local: &str) -> Option<&ImportTree> {
        self.tree
            .imports
            .iter()
            .find(|import: &&ImportTree| self.import_name(import) == local)
    }

    /// Gets the name the schema file uses for the type of the `import`: its alias or its last name.
    pub(crate) fn import_name(&self, import: &ImportTree) -> &str {
        match import.alias {
            Some(alias) => alias.text(self.source()),
            None => import
                .name
                .idents()
                .last()
                .map_or("", |ident: &Span| ident.text(self.source())),
        }
    }

    /// Gets the mod path of each schema file the schema file names, by an import or a mod path.
    pub(crate) fn named_mod_paths(&self) -> BTreeSet<String> {
        self.names()
            .into_iter()
            .filter_map(|name: &NameTree| {
                let text: String = name.to_text(self.source());
                Some(text.rsplit_once('.')?.0.to_string())
            })
            .collect()
    }

    /// Checks if the schema file names a type with the `local` name: its own type or an import.
    pub(crate) fn is_local_name(&self, local: &str) -> bool {
        self.type_dec(local).is_some() || self.import_of(local).is_some()
    }

    /// Gets the qualified name of the type at the byte `offset`, with the span at the offset.
    ///
    /// # Note
    /// - The type is the one a name names, or the one whose declaration has its name at the offset.
    /// - The span is the alias of an import when the offset is in it.
    pub(crate) fn target_at(&self, offset: usize) -> Option<(Span, String)> {
        for import in &self.tree.imports {
            if let Some(alias) = import.alias
                && span_holds(alias, offset)
            {
                return Some((alias, import.name.to_text(self.source())));
            }
        }
        for type_dec in &self.tree.type_decs {
            let type_name: Span = type_dec.type_name();
            if span_holds(type_name, offset) {
                return Some((type_name, self.qualified(type_name.text(self.source()))));
            }
        }
        let name: &NameTree = self
            .names()
            .into_iter()
            .find(|name: &&NameTree| span_holds(name.span(), offset))?;
        Some((name.span(), self.resolve(name)?))
    }
}

impl IndexedFile {
    //! Edits

    /// Gets the edit that adds the import of the type with the `qualified` name.
    ///
    /// # Note
    /// - The import goes after the last import.
    /// - Without imports, it goes above the first type declaration & its comments, or at the end.
    pub(crate) fn import_edit(&self, qualified: &str) -> TextEdit {
        let lines: LineIndex<'_> = LineIndex::new(self.source());
        let eol: &str = lines.line_ending();
        let line_of = |offset: u32| lines.range(Span::new(offset, 0)).start.line;
        if let Some(last) = self.tree().imports.last() {
            let end_pos: Position = lines.range(last.span).end;
            let after_empty: bool = lines.line_bounds(end_pos.line).is_some_and(|(_, end)| {
                self.source()[last.span.end() as usize..end]
                    .trim()
                    .is_empty()
            });
            if !after_empty {
                return TextEdit::new(
                    Range::new(end_pos, end_pos),
                    format!("{eol}import {qualified};"),
                );
            }
            if lines.has_newline(end_pos.line) {
                let at: Position = Position::new(end_pos.line + 1, 0);
                return TextEdit::new(Range::new(at, at), format!("import {qualified};{eol}"));
            }
            let at: Position = lines.after_line(end_pos.line);
            return TextEdit::new(Range::new(at, at), format!("{eol}import {qualified};{eol}"));
        }
        if let Some(first) = self.tree().type_decs.first() {
            let start: Span = first
                .comments()
                .first()
                .copied()
                .unwrap_or_else(|| first.span());
            let at: Position = Position::new(line_of(start.offset()), 0);
            return TextEdit::new(Range::new(at, at), format!("import {qualified};{eol}{eol}"));
        }
        let end: u32 = self.source().len() as u32;
        let at: Position = lines.range(Span::new(end, 0)).start;
        let text: String = match self.source().is_empty() || self.source().ends_with('\n') {
            true => format!("import {qualified};{eol}"),
            false => format!("{eol}import {qualified};{eol}"),
        };
        TextEdit::new(Range::new(at, at), text)
    }
}

/// Gets the mod path of the schema file at the `path` in the `root` folder. (ex: `a/b.pps`)
fn mod_path(root: &Path, path: &Path) -> Option<String> {
    let relative: PathBuf = path.strip_prefix(root).ok()?.with_extension("");
    let names: Vec<&str> = relative
        .iter()
        .map(|name| name.to_str())
        .collect::<Option<Vec<&str>>>()?;
    Some(names.join("."))
}

/// Gets each name in the `tree` that names a type.
///
/// A name is the name of an import, or a name in the type of a field, a case or a call.
fn names(tree: &SchemaFileTree) -> Vec<&NameTree> {
    let mut names: Vec<&NameTree> = tree
        .imports
        .iter()
        .map(|import: &ImportTree| &import.name)
        .collect();
    for type_dec in &tree.type_decs {
        for member in type_dec.members() {
            for type_tag in member.type_tags() {
                names.extend(type_tag.names());
            }
        }
    }
    names
}
